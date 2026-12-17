# Universe

Start it: `cargo run --release -p universe-app`

There are no separate scenes here: there is one world of small running models, and every higher model is
literally made of lower ones (it holds the very instances and runs them), so a lens on chemistry is a lens on
physics seen coarser, which is mathematics seen coarser. The student's verbs are **zoom** (the wheel, about the
pointer: into a running lens, through the place in its picture where a part is at work, to the very model it is
made of, still running, with its own law; or out to a coarser lens made of this one), **take away** (switch an
ingredient off, such as collisions, thermal motion, the barrier, the pump, and watch the higher law stop
holding) and its reverse, **put it back together** (open a lens with every ingredient missing and add them one
by one until the law holds). The lenses can also **play themselves** as one film from mathematics up (T).

## Try this first

1. **Find a concept.** There is no home. The first time, the app opens on the way in: the search, focused,
   and beside it the order of everything, from mathematics up (each level and branch a short list; a click
   or ↑↓, PageUp/PageDown and Enter open a lens). Type a name (*nernst*), a law's eponym (*michaelis* finds
   *Enzymes, turnover by turnover* and says it matched its pinned law, Michaelis–Menten kinetics), an AAMC
   code (*4C* lists its 44 lenses from mathematics up) or a book section (*Integrated Rate Laws*); Enter opens
   the one picked. Every result can be reached: the arrows, PageUp/PageDown or the wheel go through them,
   the foot says which are shown. Every later start opens on the lens as it was left (`last.txt` beside what is put back
   together: `~/.local/share/universe/`, or `UNIVERSE_SAVE`'s folder). **/**, **O** or *Find* come back here;
   Escape returns to the lens.
2. **See it run, with its law and what can be computed about it.** *One ion, one channel*: the membrane runs
   large; its pinned law is on the right with every letter named; under the picture the statements, each
   computed and saying from what. **Changes when**: "K⁺ inside ×0.5 (140 → 70 mM), others held: voltage
   inside?" stays hidden until you guess the way (**U** rises, **D** falls, **S** stays, or the buttons) and
   roughly how much (**J**, **K**, **L**): then the law at both settings (−89.0 → −70.5 mV, +18.5 mV, the law
   at each setting with K⁺ outside 5 mM, 310 K and the ion's charge 1 held) and two runs of the model
   measured at rest. The change starts where the slider in focus (↑↓) stands: ×10, ×0.1, ×2 or ×0.5 of it,
   the first that fits its range.
   **Measured against**: each row beside its law, as means of the run's last seconds.
3. **Take an ingredient away.** **Breaks without**: guess (**Y** it leaves its law, **N** it stays), then
   the gate's own run with it and without it; *take it away here* (or **1**) does it on the running lens.
   **Made of** names only foundations a switch proves (the drug: *A first-order reaction*, proven by taking
   away 1); numerical helpers are named as machinery, not foundations (the Nernst lens runs on chance
   meetings and has no proven foundation). **Used by** and the chain from mathematics up along the foot
   open the lenses they name.
4. **Follow a door.** A letter of the law that the pack pins to a quantity says where else it appears ("in 2
   ▸"): it opens that quantity's page, every pinned law a lens states with it, from mathematics up, each with
   its value on that lens. A law of a known form opens its form's page (*Radioactive decay*: "its form, y =
   y₀ · e^(−r·t): 5 laws"): exponential functions (b^x rewritten as e^(x·ln b)), growth, radioactive decay,
   the capacitor (only as its gap left, u = C·ε − q, the rewrite named) and a first-order reaction, each
   role's letter matched by the symbolic core and checked at 16 points. A page longer than the screen
   scrolls (the wheel over it, PageUp/PageDown). A row opens its lens; **Back** (Backspace, Alt+←) returns
   to exactly the place left: the run itself as it was, its sliders, switches, zoom, page and guesses, or
   the search that opened it; Forward (Alt+→) goes on again.
5. **Zoom down into what it is made of.** The wheel zooms about the pointer: into the picture, through the
   ringed place where a part is at work, into that part's own running lens, and back out; on a lens made of
   its formulas (*A mass hung on a spring*) into a card, which breaks its formula into its values and its
   derivation. Z in, X out, Home the whole lens, Escape one level out; drag moves, double-click flies in.

Keys on a lens: wheel or Z/X zoom (PageDown/PageUp too), drag move, double-click fly in, Home all of it,
Escape out (or closes a page), Backspace back, Space run/pause, Enter the lens's push, 1–9 take an
ingredient away/back, ↑↓ pick a slider, ←→ move it (Shift finer), U/D/S and J/K/L and Y/N the guesses, Tab
the next formula card, B put it back together, T the film (from this lens on; any key stops it), / or O the
way in, M sound. On a picture in three dimensions: drag turns it, or Q/E round, R/F up and down, [ ]
nearer and farther; V the flat picture and back.

## The way in (`crates/universe-app/src/way.rs`, search in `universe::relate::find`)

No home and no map. The way in is one screen: the search on the left (titles and keys, a key typed whole
first; the pinned law's label, other names and key; an AAMC category's code, its lenses from mathematics
up; the titles of the pinned book sections; each result says which it matched), the order of every lens on
the right (`universe::shelves`: mathematics by branch, physics by branch, then each science; each shelf's
lenses in the registry's order, each after what it is built from). Walkthroughs of the way in: `home-a` (by
name, law, code and section), `home-b` (the order), `home-c` (the doors and the way back), each at 1280x800
and at scale 2: `sh crates/universe-app/tests/run-walkthrough.sh target/release/universe-app SHOTS home-a`.

## The screen and its camera (`crates/universe-app/src/{view,say,doors,cam}.rs`)

- One composed screen a lens (`view::lens`): nothing on demand. The picture (or a formed lens's board) at
  the top left with run, push, the ingredients to take away and "put back together" under it; under them
  the statements (`say::panel`) and beside them the plot and what it is made of and used by
  (`say::links`); the chain from mathematics up along the foot (`say::chain`); on the right the title, the
  law card, the numbers measured against the law, and the sliders. A page (`doors::page`: a quantity's or a
  form's) takes the place of the picture and the statements; the right column stays.
- Every statement is computed in `universe::relate` and carries what it came from: `changes_when` (the
  row's law read at each setting from a fresh run; two runs, one seed, read where both rows rest within a
  minute, else where the law's change is clearest), `breaks_without` (the gate's own rule, `gate::taken`,
  on the gate's run), `measured_against`, `foundations` (the gate's verdict; helpers apart), `chain`,
  `quantity_occurrences` (the pack's `Formula.symbols`, never the letter), `form_family` (the pinned
  equation read as a tree of `sym`, its exponential shape decided by the normal form). The long ones run
  on their own threads; the screen says "working…" until they come.
- Where a letter's quantity comes from (`xtask build`): the law's Wikidata item's "in defining formula"
  symbols; the source's glossary term that names a symbol; the source's own legend after the equation
  ("T is temperature on the Kelvin scale": the one concept so named, a Wikidata item before a source's own
  term); a quantity or constant whose Wikidata defining formula (P2534) is the same equation, letters with
  their subscripts, operators, fractions and brackets in order, where one item alone is (none does today:
  the membrane potential's is `E_eq,K+` of the potassium ion's brackets, not the Nernst law as pinned, so
  its E opens no page). A slider written with the law's letter (`Param::sym`: T, a, k_cat, or the form's
  name for it: `relate::slider_letter`, read by the law card and the page alike) is that quantity on its
  lens; a quantity's page shows each lens's value (a slider's, now or at its start; a
  constant's from the pinned CODATA table).
- The projector's view (`view::present`, F5 or *Present*): the picture large on the left, the title, the
  law and the statements set larger on the right (`Ui::big`).
- The layout's rule, held by `no_label_is_cut_or_lies_over_another` at 1024x680, 1280x800, 1440x900 and
  1920x1080 (every label inside the window, a page checked at each of its rows, failing if the statements
  are not worked out): a label is set smaller (to two thirds) before it is cut, long lines wrap, chips flow
  onto a second row, a board's crowded marks are left out.
- The law card's letters (`law_card`, `idents`): every name in the pinned equation's tree, each named by the
  slider written with it (`Param::sym`, or the form's name for that parameter), else by `universe::NAMED`
  (a lens's letters that are no slider: a name and a unit, nothing more), else by the pack's own symbol
  concept for it, else by the formula card that computes it (its ink and its value now). A letter the pack
  pins is a door ("in N ▸").
- Back and Forward (`doors::Stop`): the place (`doors::Place`: the lens, its sliders, switches and settings
  inside its parts, the zoom path, the camera, the flat or 3D view, the slider in focus, the page, the
  guesses on it, each by its whole question), the run left there (kept live in the session; only a place
  kept between runs is made again from its settings), and the way in where it was open (as typed and
  picked). Tests: `back_restores_the_place_left_and_forward_the_place_after`,
  `back_returns_the_run_left_not_a_new_one`, `back_returns_to_the_search_that_opened_a_lens`,
  `a_guess_belongs_to_its_place_and_its_question`.
- The camera (`cam::Cam`): a picture's scale against its place and its middle; `cam_to` is where the wheel,
  a key or a drag sends it, and `cam` follows it smoothly (scale by ratio). Scaled `ENTER` (2.6) times over a
  part's place, the zoom passes into the part (`Cam::into_part`: its window `WINDOW`, a tenth of the picture,
  where its place is); below a tenth, out into the holder (`Cam::out_of_part`, the exact inverse; a test
  checks it); at the lens itself below `OUT`, out to the first lens built on it. A moment after the wheel
  stops, a part smaller than its place grows whole (or, going out, goes on out), and a magnified picture
  keeps covering its place (`Cam::bounded`).
- Text follows the zoom (`view::label_px`): picture labels, 3D labels, a board's cards and their marks;
  never under 10 px nor over 30. A board is laid out at its unzoomed size and scaled whole. Test:
  `labels_follow_the_zoom_within_readable_bounds`.
- Pictures in three dimensions get one small pipeline a scene (`atlas_solid::shader(palette, scenes, i)`:
  the core, that scene and the scenes whose functions it calls), built when the scene is first drawn. One
  shader joining every scene made the laptop's GPU driver (Mesa, Asahi) spend a minute unrolling it and then
  overflow its stack: the app never opened there.
- `UNIVERSE_HITS=1` prints every place to press each time they change (for writing pointer scripts); the pointer walkthroughs run through `crates/universe-app/tests/walk.py`, whose `aim NAME` puts the pointer on the place named NAME where it is now (`open:first-order`, `quantity:Q264647` by the quantity's concept key), so a row or a letter is pressed by what it is, not where it was.

## Every slider matters (`universe::sliders`, `universe-app --sliders`)

Each lens is run 20 s with one slider at its least and again at its most (same seed), and once more at its
least from another seed for what chance alone changes. A slider changes what is seen *clearly* when, beyond
what chance alone changes the same item, a row moves by a tenth of its size, or a curve of the plot by a
twentieth of its axis on average (or an axis's range by a tenth), or the picture's shapes by a fiftieth of
its width on average (or one shape by a fifth, or their number or colours by a tenth; in three dimensions
also the scene's numbers by a twentieth of their size, or the camera turned). `sliders::UNCLEAR` lists the
sliders that do not, each with why; the test keeps it exact. Now: one, inequality's stake (it sets how fast
the town comes to its spread, not the spread).

## The levels are crates; units are types

- **One crate a level, each on the one below.** `universe-core` is the framework (the `Lens` and the
  `Model`, the link gate, the writer's kit, the algebra's machinery, the solid pictures, the units'
  machinery). Above it, in order: `universe-math`, `universe-physics`, `universe-chemistry`,
  `universe-biology`, `universe-psychology`, `universe-sociology`; each depends only on the one below and
  re-exports it, so inside any level `crate::math`, `crate::phys`, `crate::kit`, `crate::Lens` resolve
  exactly as far down as the level reaches. `universe` stands on the highest: it hands every level's lenses
  to the framework (`universe::install`, the registry), and holds the shelves, the letters, the slider check
  and the tests across levels; `universe-app` is on top. A use of a higher level from a lower one does not
  compile (a `compile_fail` doctest at every boundary), and `the_crate_graph_only_points_down_the_ladder`
  reads `cargo metadata` and fails on any edge up the ladder (it injects some to be sure).
- **Dimensions as types** (`universe_core::units`, written here, no units crate): a dimension is seven
  exponents as type-level integers (`Exp<L, M, T, I, Θ, N, J>`, the integers generated by
  `universe-core/build.rs`); `Times`, `Per` and `Root` compute a product's, a quotient's and a root's at
  compile time. A `Unit` is a type with its dimension, its size in SI and its symbol; a unit a student
  reads is printed from its type, never written where it is used. The framework has only the machinery and
  the pure number; the named dimensions and units (`Length`, `Metre`, `Newton`, `Millimolar`, …) are
  physics's (`universe_physics::units`), so mathematics cannot name one, and its forms, sliders and rows
  carry none.
- **Formulas with units.** A formed lens of physics is built with `algebra::Build<TimeUnit>`, whose nodes
  are `N<Dimension>`: `m * a` of a mass and an acceleration is a force, a length added to a time or the sine
  of a length does not compile, an integral's rate times the time must be what it moves. Each node keeps the
  unit its types left (a `Measure`); `Form::check_units` recomputes them from the formulas when the form is
  run, which is how a form wired by name while the program runs (`Build::on(form).find::<Ampere>("I")`, the
  capacitor's heat on the circuit's form) is held to its units.
- **Units by value.** A quantity is a `Q<Unit>`; quantities of any units multiply, divide and take roots
  into the coherent SI unit of the computed dimension (`Si<D>`, which has no symbol), and are named where
  they are read: `(m * g / k).to::<Metre>()` compiles only if the dimension is a length. Only a `Named`
  unit (every unit of `units.rs`, and the pure number) can be a slider, a row, an axis or a dial, so a
  product cannot reach the screen unnamed. The constants of physics are quantities (`phys::constants`;
  one standard gravity, one Coulomb's constant). A unit has a kind beyond its dimension (`units::Kind`):
  hertz and radians a second do not convert into each other (`units::angular` adds the 2π), an angle
  (`Radian`, `Degree`, in the core for mathematics) is not a plain number, one count
  (`units::count::People`) is not another; `.to()` between kinds does not compile. The degree Celsius is
  a shifted scale (`Shifted<Temperature>`): nothing multiplies it, it reaches kelvin only through
  `absolute()`, and a law multiplies how far it lies above its zero (`above_zero()`). The decibel is a
  level, with no arithmetic but adding.
- **Sliders and rows.** A hand-modelled lens reads its sliders as quantities and holds its state as
  quantities: `const LENGTH: Slider<Metre> = Slider::new(0, Range::new("length", 0.2, 3., 1.))`,
  `PARAMS = &[LENGTH.param, …]`, `LENGTH.read(values)` is a `Q<Metre>` kept in a `Q<Metre>` field (the
  closed pipe is the pattern; the multiplication lens is a form's, `Build::<Pure>`). A formed lens names its nodes by `Letter`s with their units
  (`const M: Letter<Kilogram> = Letter::new("m")`; `b.slider(MASS, M)`, `b.named(force / m, A)`,
  `b.integral_as(X)`) and reads them back as quantities (`run.q(M)`), so the unit of what a row reads from a
  run is the unit it was built with. Every row is a `Row<Unit>`: `Row::new("period", swing)
  .against(law::spring_period(run.q(M), run.q(K))).row()` does not compile against a law of another unit.
  `Param::new`, `Observable::new` and their `.of`, `.word` and `.unit`, `Given::untyped` and `Form::param`
  are the old, untyped way: deprecated, and forbidden in mathematics, physics and chemistry
  (`#![forbid(deprecated)]` at each root, so no file can allow it back; compile-fail doctests and a test that
  no line allows it); biology and above keep it until they are rebuilt. A kernel of mathematics that counts in whatever its
  holder counts in (a sum of arrows, a spread, a decay's clock) holds a `units::Given`, made only from a
  unit's type (`Given::of::<Year>()`), and shows its rows in it (`Observable::given`); a form's node is read
  as a row in the unit its builder gave it (`Run::row`). A count is a `Count`, or a row in a unit of
  counting.
- **Plots and dials.** An axis is `Axis::new(name, min, max)` with `.of::<Unit>()`, `.word("share")` or
  `.unit(measure)`; a dial's `unit` is a `Measure` from a type. `kit::Graph::<Kilogram, Second>::new(x, y)
  .law(|m| law::spring_period(m, k)).measured(name, trace, pairs, ink)` draws a law from quantities to
  quantities and points as pairs of them: a law of another unit does not compile.

## The polish of mathematics and physics: what is checked (step 8)

- **The census** (`cargo xtask census`, `universe::census`): every loose end of mathematics and physics a
  rule finds (untyped rows and sliders, letters of a pinned law with no quantity or name, sliders the law
  does not name, laws planned and not pinned, links planned and not held, a name in two units, a row that
  is its own law, state kept as a bare number…), written to `reports/census.md` and `census.tsv`. Its test
  holds the entries one by one (`census/held.tsv`): a new one fails, a fixed one fails until its line goes.
  Every entry that stays says why (`census/honest.tsv`: kind, lens or level, what, reason; shown beside
  each entry in `census.md`), and a test fails on an entry with no reason or a reason no entry needs.
- **Parts.** A spine concept is made of its `parts` (exactly what its lens holds and runs, its
  `built_from`; a test holds them equal), and of nothing else (step 8b below). A
  part marked on a form's node is made of that lens only when marked at the one place that lens offers
  its law (`Lens::offer`, its law's entry point; `gate::refused_marks`: a mark on fixed numbers, on a
  slider, or on arithmetic typed again, in that lens's own file or not, is refused; a mark the holder made
  names a lens it uses, a door to it). A part held and run must be read: its result taken away inside the
  running lens by the gate itself (each of its switches, on every instance held, through `Model::part_mut`;
  a part with no switch of its own, by the ingredients its own proofs take away inside it), a row moves
  (`gate::unread`); what is fed to a part (its sliders) proves nothing; mathematics is held to this as every
  level is. `gate::UNPROVEN` lists only lenses of biology and above whose held parts
  the gate cannot yet see read (review 8.5, F2), each with its reason.
- **Pins** (`xtask/src/build.rs`): the planned laws of the physics spine pinned from University Physics,
  and from Wikipedia where no pinned book prints one; a formula's letters named by the law's Wikidata item
  (its formula's letters, read from their TeX), by the book's sentence after the equation, or by
  `LETTER_WORDS` (the law, the letter, the book's own words for it, the quantity's item; the build refuses
  words its module does not hold). A letter of a mathematics equation names a number of that equation, not
  a quantity, and stays unpinned with that reason.

## How "built from" is real

- `crates/universe-*` hold every model, one crate a level. A `Lens` (key, title, level, scale, `built_from`, parameters,
  switches, the pack's formula key) describes how a student sees a `Model`; `Model::parts()` returns the
  lower models it holds and runs, each with its lens's key. Zooming in draws exactly those instances.
- The tests in `crates/universe/src/tests.rs` prove the declarations: for every lens, the keys of the parts its
  running model holds equal its `built_from`, and each part is actually run (its numbers or picture change as
  the higher model steps); every key exists; a lens is built only from lenses of its own level or purer; the graph has no cycles; every non-mathematics lens reaches mathematics through what it is made of.
- The link gate (below) judges every lens: each switch names the part it takes away and the rows it must
  break, and the test runs it on and off; a lens that does not pass yet is on one checked list of exemptions.
  A part of a form proven by a marked node must be that lens's own law running: marked at the place the
  part offers its law (`Lens::offer`, `gate::refused_marks`); a constant, a slider or arithmetic typed
  again labelled with a lens's key holds no instance of it, and the gate refuses it. A part a model holds
  must be read: the gate takes its result away inside the running lens and a row must move (`gate::unread`).
  Every part node of a form is read too (`gate::instances_unread`, no lens excepted): asked wrong alone, at the
  start settings or (where it is 0 there) with one slider at its least or most, some row leaves its law (a
  fault such as a row that is no number is said as a fault, never counted as a read). A node
  whose right answer is 0 (exactly, or a pure number to rounding) is asked wrong as `WRONG_BY − 1`, since no factor
  moves a 0. Two more rules hold every lens, with no list of exceptions: no row is judged before it has a
  measurement (`Observable::waiting`), and no scored row is too small for the judge to see (a row of molecular
  size is shown in a unit of its size; a row crossing 0 is judged against its own size, `Row::sized`).
- The spines (`math::spine`, `phys::spine`) say for each concept what it is made of (`parts`: exactly its
  lens's `built_from`, held and run, a test holds them equal); every link a part whose code runs (since
  step U no link is dropped, below).
- Two more tests walk the running world: the long chains (inhibitor → enzyme → equilibrium → meetings → gas →
  collisions → vector sum; synapses → action potential → membrane → Nernst → chance meetings → small step; ...)
  are there through `parts()`, and taking an ingredient away breaks the law above it (equilibrium without its
  backward step, light through a solution without independent absorbers, haemoglobin without its tense shape,
  two slits with one closed).
- Agreement with the lens beneath, in its limit, is tested per lens: a first-order reaction is the decay
  beneath it (half gone in one half-life, ln[A] slope −k); many chance meetings follow the rate equations; the
  pendulum's small swings keep the oscillator's period and wide ones take 1.18 times as long at 90°; the probe's
  two turning vectors give the two-slit brightness to 1e-6; the gas's velocity components are the Gaussian
  beneath it; collisions keep momentum (with what the walls gave) and energy when elastic; the lens's bending
  satisfies the n₁ sin θ₁ = n₂ sin θ₂ that the refraction lens finds by small steps; the cell's ΔG is −nF
  times its Nernst voltage.
- The gate reaches a held part itself (`Model::part_mut`, the very instance running) and takes its
  ingredient away there by the part's own code, never by the holder's word that it did.
- Taking away reaches inside: one walk, `change_inside(model, path, change)` (each holder gives its hand on a
  part, `Model::hand` and `Model::part_mut`, and hears of the change, `Model::changed_inside`), lets a lens take
  away an ingredient of a part deep inside it while it runs (through about forty holders: the doses' decay
  inside the drug, the gas and its collisions inside pressure, the equilibrium's gas, the enzyme's binding,
  the lung's haemoglobin, the membrane's channels, the walks inside the wire and the town, …); a test takes every reachable ingredient away inside every lens and runs it, and one shows
  the drug's law bending when its doses' units wear out.
- A lower model held where its own law does not reach says so instead of showing a false failure: walkers
  between a holder's walls (no n a²), one ion sharing a membrane with another (its Nernst potential a level,
  not the voltage's law), a binding drained by an enzyme's turnover (K where it would come to), a two-state
  crowd whose rates are set from outside (measured against where they lead).
- Starting values a pinned source prints: the kidney's filtration rate (125 mL/min), the heart's rate and
  stroke volume (75 a minute, 70 mL) and the lung's oxygen in the air sac (104 mmHg) start at the numbers
  OpenStax Anatomy and Physiology 2e prints. Only those are credited, by name ("heart rate, stroke volume as
  printed in Anatomy and Physiology 2e"), and the lens says the other sliders are the student's settings;
  `universe::PRINTED` names the words, and a test reads them in the pinned text.
  *Two wires side by side* shows University Physics 2's parallel-resistor equation.
- Where a part is at work is declared and tested: `Model::spots()` gives the place in the picture for each
  part (the gas inside the box, the channel in the membrane, the probe on the screen); the app rings it, ties
  it by a thread to the part's running window under "made of", and zooms through it. A test keeps every place
  inside the picture.
- More printed values: the kidney's filter starts at the 55, 15 and 30 mm Hg Anatomy and Physiology 2e prints
  (and passes the 125 mL/min it prints). Carbon dating's half-life is no longer printed: the β model computes it from carbon-14's measured log ft (ENSDF).
- Under an equation the source's own glossary line for what it states is shown word for word, with its credit.
- Every lens is opened and shot in a script walkthrough (175 top-level shots `L000`–`L174`, generated from the registry), and every lens
  made of others is zoomed into once: `sh crates/universe-app/tests/run-walkthrough.sh
  target/release/universe-app SHOTS all` (also `pointer`, `keys`, `pointer-2x`, `film`, and `first-keys` and
  `first-pointer`: the steps of "Try this first" by keys and by pointer, a shot after every action). The
  scripts name lenses (`@tab KEY`, `@cursor KEY`); the runner works out the keys and the places from the app.
- A measured value counted from chance events (the decay's count in the last hour) carries its Poisson
  spread, and its light judges it in standard deviations (within two: green), so ordinary counting noise
  does not light red.
- Walkers on a lattice that land exactly on one spread count half there, so the Gaussian's share within
  one spread meets the smooth curve's 0.683 instead of reading high.

## Every link a part that runs (step 8b)

A lens never writes again what a lower concept computes: it calls that concept's code. Four shapes, each in
`runs/split.md`: an **entry** (the lower concept's law as a piece of the higher form, marked at the one place
it offers itself, `Lens::offer`), a **law called** (`universe_core::law::Law`: a function of the lower
concept's file the higher lens calls on its run), a **model held** (the lower lens's model running inside,
`Model::parts`), and a **theorem as a check** (the theorem's own code run on this run, what it finds shown: the
fundamental theorem calls the mean value theorem's code for the c it promises).

- The gate proves every link: the part taken away, or its law asked to give a wrong answer (×1.3), and a row
  of the higher lens leaves its law (`gate::judge`). A switch proves a part alone only where the lens holds the
  part as a model it runs; any other part is proven by its law called too, so a teaching switch cannot stand
  for a law the lens typed again. A lens that types a lower concept's law again in its own
  file is refused (`no_lens_types_a_lower_concepts_law_again_unless_it_says_why`); none is kept (the finite
  well's Newton seed is the box's level by the matter wave's own entry, the same node its row reads).
- The spines hold only `parts`: mathematics 175 concepts, 696 parts; physics 203 concepts, 1060 parts. The
  `uses` field is gone from both spines, the census and the screen. At step 8b's start mathematics had 19 parts
  and 353 uses, physics 162 parts and 716 uses.
- Every link runs: no link is dropped (`Drop`, `Dropped` and both spines' `DROPPED` are deleted, step U). The
  number lenses' laws run on real, typed quantities (addition's `plus`/`plus_in`, multiplication's
  `product`/`times_in`, fractions' `fraction`/`fraction_in`, negatives' `negative`/`negative_of`, ratio's
  `ratio_of`), and a slider that was a given input now feeds the lower concept's own code, whose answer the rows
  read. Each link below was dropped at step 8b and runs since step U, proven by the gate (`universe-app --gate
  <concept>` lists it among `proven`).

### Links that were dropped and run since step U

| concept ← link | how it runs |
|---|---|
| weight ← multiplication | w = m·g by `times_in`; `weighs` by `product` |
| parallel-wires ← fractions | the pair's measured V/I by `fraction` |
| charges ← electric-charge | the charge set counted in electrons and carried by `charge_of`, n·e |
| bernoulli ← addition | p₁ + ½ρv₁² by `plus_in` |
| energy-conservation ← addition | E = K + U by `plus_in` |
| factoring ← multiplication | (x − r₁)·(x − r₂) by `times_in` |
| arithmetic-sequence ← addition | each step x(n) + d by `plus_in` |
| expressions ← multiplication | a·(b + c) by `times_in` |
| expressions ← negatives | a·(b + c) − a·b by adding the opposite (`negative_of`), against a·c |
| expressions ← fractions | a·(b + c) / a by `fraction_in`, against b + c |
| quantities ← multiplication | the rod given back, n·u, by `times_in` |
| dimensions ← fractions | h/√(g·h) by `fraction_in`; `time_scale_of` by `fraction` |
| rolling ← addition | ½mv² + ½Iω² by `plus_in` |
| position ← quantities | each leg set counted in metres and carried by `quantity_of`, n·1 m |
| density-pressure ← fractions | ρ = m/V and p = F/A by `fraction_in` |
| density-pressure ← force | the force pressing the block down, the forces on it added by `net_force` |
| density-pressure ← ratio | "times as dense as water", like over like, by `ratio` |
| flow-continuity ← velocity | the speed in timed over a 1.25 m stretch by `average_velocity` |
| flow-continuity ← density-pressure | the water's density, a slice's mass over its volume, by `density_from` |
| navier-stokes ← gradient | the push on each layer, the gradient (`gradient_in`) of the pressure's fall |
| pipe-flow ← depth | the drop over a metre as a column of the liquid, its ρgh by `column_of` |
| thermal-radiation ← temperature | the walls set in °C, put on the kelvin scale by temperature's `on_kelvin_scale` |
| gas-speeds ← temperature | the thermostat holds temperature's `kelvin(θ)` of the slider's Celsius |
| boltzmann-factor ← potential-energy | each level's energy, kept against the spring's pull, by `kept_along` (−∫F dx) |
| sound-waves ← density-pressure | the slices' density, the tube's air over its volume, by `density_of` |
| echo ← sound-waves | the pulse at the tissue's speed √(B/ρ) by `sound_speed_of` |
| series-wires ← addition | each wire's measured V/I added by `plus` |
| electric-charge ← addition | the cloth's charge q₀ + N·e, and the two together, by `plus_in` |
| electric-power ← multiplication | P = I²·R by `times_in` |
| force-on-wire ← electric-current | the current set as the rod's electrons drifting, carried by `current_of`, n·v·A·e |
| laplace-potential ← conductors | the box's wall held by conductors' `surface_at` (no field left inside a conductor) |
| mass-energy ← multiplication | the rest energy measured as m·c² by `product` |
| exclusion ← hydrogen-atom | the l each shell has from hydrogen's own level search (`lowest_n`, `ls_in_shell`) |
| polariser ← em-wave | the light through each square metre, ½·ε₀·v·E², v by `light_speed_of` |
| huygens ← em-wave | the glass's speed by `light_speed_in(μ₀, ε₂)`, ε₂ held from the slider v₂/v₁ |
| radioactive-decay ← binding-energy | the sample is polonium-210; the energy its decays freed, Q from the bindings by `binding` (its half-life is still set; `alpha-decay` now computes polonium-210's by α tunnelling, and step 9's writers make the lens take it from there) |

### Links taken off: no step of the run uses them

Planned as links once, they were never computed by the lens; not drops (nothing of the lower concept was
needed), each ruled on its writer's evidence:

ohm ← drag, viscosity ← friction, viscosity ← flow-continuity, navier-stokes ← bernoulli, magnetic-force ← electric-current, damped ← drag, sound-waves ← wave-motion, temperature ← order, newton-method ← chain-rule, terminal-speed ← first-order-linear, sound ← sound-waves, bohr ← rutherford, binding-energy ← rutherford, exclusion ← choosing, legendre ← separation, laguerre ← separation, faraday ← force-on-wire, flow-continuity ← divergence, laser ← exponential-function, schrodinger ← eigen, quantum-oscillator ← eigen, diffusion ← drag, hydrogen-atom ← separation, thermal-contact ← first-order-linear, string-wave ← wave-motion, sound ← wave-energy, wave-spectrum ← interference, physical-pendulum ← oscillator (the body swings by the pendulum's pull, the sine's, stepped; no step runs the linear oscillator's law), conduction ← gradient (the flow is Fick's k·ΔT/Δx across each slice, a difference over a thickness; gradient's ∇ of a field is not computed in the run), resonance ← damped (the steady swing is the damped and driven oscillator's law, a part of mathematics; the free swing's own decay is never computed).


Re-checked at step U by each writer in its folders: each is still true, except surface-tension ← potential-energy, which now runs (the surface's energy row is the energy kept growing the drop from nothing, by potential energy's own law).
### Run inside a part

The lower concept's code runs, inside a part the lens holds or calls, so it is not on the lens's own line:

- length-contraction, relativistic-doppler ← roots: inside time dilation's entry.
- hanging-spring ← roots, sine, oscillator: inside simple harmonic motion's entries.
- simple-harmonic ← sine, cosine-tangent: inside the oscillator's swing and the cosine's slope.
- draining-tank ← roots: inside Bernoulli's outflow speed.
- momentum-conservation ← negatives: inside Newton's third law's push back.
- force-on-wire ← cross-product: inside the magnetic force's push.
- settling ← exponential-function: inside the Boltzmann factor's law.
- vector-sum ← sine: inside the vector's own heading.
- fourier-transform ← sine: inside Euler's formula.
- legendre ← power: inside the polynomial's law.
- schrodinger, tunnelling ← complex: inside the Born rule.
- matter-wave ← sine: inside separation's mode shape.

Re-checked at step U (each writer in its folders; vector-sum, fourier-transform, legendre and matter-wave by
the integrator, in their code): each is still true.

### Chemistry runs physics (step 9)

Step 9 rebuilt chemistry on physics by the same rule as mathematics and physics. Chemistry now meets every
rule the two levels below meet:

- **Every link a part that runs, proven by the gate**, with no exception: no chemistry lens is in
  `gate::UNPROVEN`. Each lens's parts are in chemistry's spine (`chem/spine.rs`, 59 concepts in 11 branches),
  which is their one source (`spine::lens_of`).
- **No law typed again.** A chemistry model calls the lower concept's code: the Boltzmann factor for every lean
  with temperature or voltage, Coulomb's push for charges, spectra for photons, pressure and gas speeds for
  gases, the logarithm, the root and the quadratic for pH and equilibria, free energy's −nFE for a cell. The
  census reads every chemistry file for calls typed inline and holds each with why (a prediction, a picture or
  a spread, worked apart).
- **Typed**: the untyped path is forbidden in chemistry (`#![forbid(deprecated)]`).
- **The census covers chemistry**: every loose end it finds is held in `census/held.tsv` with its reason.
- **New concepts the MCAT asks for**, each made of the physics and mathematics it stands on and pinned from an
  open source where one prints its equation: le-chatelier, electrolysis, concentration-cell, water-ionization,
  extraction, freezing-depression, periodic-trends, hund, hybridisation, molecular-orbitals,
  intermolecular-forces, chirality, uv-vis, bond-enthalpy, moles, entropy-of-mixing, redox, henry,
  partial-pressures, real-gas, mass-spec.
- **Measured data, each read back from its pinned source by a test**: the NNDC's evaluated log ft of 33 β branches
  (`nuclides::BETA`, ENSDF), the isotopes' abundances (`nuclides::ABUNDANCES`), the standard electrode potentials
  and the first ionization energies of the neutral atoms H to Ca from NIST's Atomic Spectra Database
  (`universe_chemistry::elements`).

**The decay model.** A half-life is computed, not set:

- **α decay (Gamow)** (`alpha-decay`): Q from the bindings, the Coulomb wall as the energy kept against
  Coulomb's push, κ by the finite well's law, G = ∫κ dr by the integral's strips, the chance through by
  tunnelling's law, the knocks a second from kinetic energy and the nuclear radius, t½ = ln 2/λ by the
  logarithm's law. 18 even-even emitters from ²¹²Po (0.299 µs) to ²³²Th (14 Gyr) each come within a factor 40 of
  their measured half-life (`Row::within_factor(50.)`). Its reduced mass is the centre of mass's own law.
- **β decay (Fermi)** (`beta-decay`): Q from the masses, the rate from the Fermi integral f(Z, Q) (the spectrum
  with the Fermi function, by the integral's strips), and ft. For the superallowed 0⁺→0⁺ decays (¹⁴O, ¹⁰C,
  ²⁶ᵐAl) ft is computed from G_F and V_ud (3144 s), and their half-lives come within 2 %. For the others, ft is
  each branch's measured log ft (ENSDF), shown as measured input, not a prediction. Carbon-14's 5,700 years for
  dating come this way, and the dater reads ages by the model's own half-life. A unique first-forbidden branch
  (strontium-90, yttrium-90, the medicine pair) spreads its electrons by p² + q², the pinned tree-level amplitude
  (arXiv:2409.18115, eq. 16) averaged over the angle by the integral's strips, so its ENSDF log f₁ᵘt gives its
  half-life (27.2 yr against 28.9, 59.7 h against 64.1). Potassium-40's third-forbidden branch is left out: no
  pinned source gives its spread.
- **The lenses that take a half-life take it from the model**: radioactive-decay, decay-chain, dating and
  decay-kinds, each proven by the gate.

## Pictures in three dimensions

*A competitive inhibitor* (and *Enzymes, turnover by turnover*), *Where hydrogen's electron is found*, *A
membrane finds its resting voltage* (and its parts, *One ion, one channel*), *An action potential* (its
channels open as m³h and n⁴) and *Haemoglobin takes up oxygen* draw their picture in three dimensions in place
of the flat one; the table, plot, sliders and "made of" are unchanged. The model stays the science: `Model::solid` writes its state now into
a buffer of floats (`universe::solid::Solid`), and one WGSL file per scene (`crates/universe-core/src/solid/*.wgsl`)
draws only that, raymarched by `crates/atlas-solid` (signed distance fields, soft shadow, ambient occlusion,
glow, bloom, jittered frames gathered while still; the picture stops redrawing once gathered). Labels on points
of the scene are projected through the same camera the shader uses, and placed so no two overlap. The film
(T) turns the camera slowly and pushes in, from when each lens opens. The scenes' colours are the flat
pictures' inks (`universe::solid::palette`), so an ion or a lipid is one colour in 2D and 3D.
A test per scene reads the buffer back against the model; one test validates the shader and every scene's
places. One more scene: a `solid()` on the model (about 60 lines), one WGSL file (50 to 110 lines), one line in
`universe::solid::SCENES`.

## Lenses made of their formulas (`universe::algebra`)

The spring, projectile, RC circuit, orbit, two charges, two slits, standing wave, terminal speed and
magnetic circle, and the sine, superposition, oscillator, logistic, integral, growth, logarithm, Fourier,
geometric, vector-sum and wave-equation lenses are not hand-written models: each is a
`Form` (`crates/universe-core/src/algebra/mod.rs`), an arena of elementary formulas (`Op`: sum, product,
quotient, sin, exp, sqrt, a parameter, the time, a coordinate, and `Integral`, the one node with state,
which may be fed by a node made after it so feedback loops close). One form is evaluated on the CPU with
its gradient in space, compiled to WGSL for a field picture (`Form::wgsl`, same numbers as the CPU),
printed as the formula the code evaluates (`Form::show`) and drawn node by node with a glyph per op
(`algebra::glyph`). `Algebra` (`algebra/model.rs`) makes a form a `Model`: a `Spec` adds its rows
(measured against the pinned law), its picture, plot and where each formula is at work (`places`).

- **Parts are switches.** `f.term(node, name)` (0 when taken away) or `f.factor(node, name)` (1) or
  `f.mark(node, name, neutral, Some(lens))` marks a node a part; a lens with `switches:
  algebra::FROM_PARTS` gets one switch a part, and the link gate judges each by the "every row" rule (some
  row with a law must break; none may miss with the part there). A part naming a lens it is built from
  removes that lens for the gate. A lower lens run beside the form goes in `subs` (fed from the run every
  step); when what the lens measures is done by that lower lens, `held_view` reads rows, picture and plot
  from it (the standing wave's string is the wave equation's).
- **The board.** On a formed lens the app shows the object large in the middle and each named formula as
  a live card beside its place, with a leader line and wires carrying pulses between cards; Tab or a click
  picks a card (its part lit), the wheel over it (or Z) grows it beside the running object, a notch more (or
  Z again) opens that formula's own lens;
  a click on the object names the formula at work there; a part's card takes it away. The film walks each
  formed lens's cards one by one before it takes a part away.
- **Many terms, steps and pieces.** `f.series(n, term)` adds a term made of `f.index()` (k) n times, n a
  node (a slider): Fourier, vector-sum. `f.iterate(n, next, start)` takes a step made of `f.prev(..)` n
  times: geometric. `f.item(first, stride, ..)` reads the k-th of a list of given numbers (a holder's
  vectors). `f.lattice(n)` runs n copies of the form side by side, each with its own integrals;
  `f.site()` is the piece's number j and `f.neighbour(u, ±1, ..)` an integral as it is in the piece
  beside (0 past the held ends): the wave equation is one piece's formulas and its coupling.
- **Holding a formed lens.** A lens that needs a lower one holds it as an `Algebra`: `math::sequence(a₁,
  r)` with the `Sequence` trait (`grow`, `restart`, `last`, `law`), `math::logarithm()` and
  `math::log_of`, `math::arrows(what)` with `Arrows` (`show`, `sum`, `vectors`, `expected`),
  `math::crowded()` with `Crowded` (`grows`, `advance`, `law`). None has a clock of its own.
- **A form beside a picture.** A lens whose model is a few smooth formulas can keep its own drawing:
  its spec builds the lens's struct from the run each frame and calls that struct's `draw`, `plot`,
  `solid_state` and `observables` (see `terminal_speed.rs`, `magnetic_circle.rs`).
- **One more lens:** `cargo xtask new-lens <level> <key> --algebra` writes a working formed lens (a loss
  y = ∫ −k·y dt, its loss a part, a vessel, the law test); replace the form, rows and picture. A formula
  is a few lines of `Form` calls (mathematics: pure numbers) or of `Build` calls with units (physics and
  above); name each quantity (`b.name::<Newton>(w, "W")`) so it gets a card, and give it a place in
  `places` so its card stands beside it.

## Symbolic mathematics, our own (`universe_core::sym`, rules in `universe_math::math::rules`)

- **The language** (`sym/tree.rs`): a `Tree` of numbers (exact fractions), symbols (a `Book` gives
  each a name, a dimension and a value), `+`, `·`, powers, sin, cos, exp, ln and d/dx. A difference,
  a quotient and a square root are written in those and printed back as a student writes them
  (`−k·x`, `2·x/(k·m)`, `√(k/m)`). `eval` gives a value (a derivative by a central difference), `dim`
  the dimension or where two do not fit.
- **Rules are data** (`Rule::eq` used both ways, `Rule::to` left to right): a name, the rung (the
  mathematics lens where it is first true), two s-expressions over holes and conditions (`When::
  Symbol`, `FreeOf`, `NotZero`, `Number`, `Whole`, `Positive`; a rule that needs a positive value is
  never used by saturation). `check_rule` fills the holes 40 ways with random expressions and
  compares the two sides at 24 points each, and tries every way of giving the holes one of four
  dimensions: a side that does not fit where the other does is refused (it refused `(a·b)^½ =
  a^½·b^½`: half a metre's power has no whole unit). Every rule's rung must be a lens of mathematics.
- **The e-graph** (`sym/egraph.rs`): every node kept as added, classes by union-find, equal ops over
  equal arguments joined (congruence), numbers folded, a proof forest whose edges say why: a rule
  (forwards or read back), equal arguments, or arithmetic. `run` saturates within `Limits`;
  `extract(id, Purpose::{Read, Gpu, Spread})` picks the cheapest form for a purpose; `explain(a, b)`
  gives the derivation, whole expressions one rewrite apart, each subtree tagged with its id so a
  picture can follow it. `simplify` saturates, extracts and starts again from the extracted form
  (small graphs, derivations joined). Same input, same derivation.
- **Calculus** (`sym/calculus.rs`): `derivative` (by the rules; none if a d/dx is left), `taylor` (the
  polynomial to any power about a point), `antiderivative` (the table at accumulation, `∫`, each entry and
  each answer checked by its derivative; an antiderivative evaluates as the one that is 0 at 0, so
  linearity rules check numerically), `approximate` (a Taylor polynomial about a point and the range,
  walked out from the point, where it stays within 1% of how far it has moved: sin θ ≈ θ up to 0.245
  rad, the pendulum's row "sin θ ≈ θ to 1% up to 14.0°"; a Morse well's harmonic part, a test).
- **Derivations** (`sym/derive.rs`, drawn by `algebra/derived.rs`): a card's quantity from its parts,
  one state a zoom step: each named formula and each integral as a rate, each definition put in, a
  speed's integral as a second derivative, simplified (the rules used named), solved: x′ = f(t) by an
  antiderivative; a linear equation with constant coefficients by its closed form (coefficients by
  symbolic derivatives, linearity checked at points, the closed form put back into its equation must
  leave 0 at 16 times and give the start); a nonlinear one by its straight line about where it rests
  (Newton's method; the point x* and slopes c₁, c₂ as symbols with units) with the measured range where
  the line holds, then that line's closed form (terminal speed, the logistic's start). On a board the
  wheel over a grown card walks it, one notch a step, terms travelling between steps.
- **Special functions and hydrogen** (`universe_math::math::special`, the lens `orbitals`): the
  Legendre polynomials by Rodrigues' formula (derivatives by the rules), the associated Legendre
  polynomial part, the solid spherical harmonics rˡY_lm as polynomials in x, y, z, the associated
  Laguerre polynomials, each at a lens of mathematics (sine, growth) and each checked against its
  differential equation symbolically; ψ_nlm = e^(−r/n) L_(n−l−1)^(2l+1)(2r/n) rˡY_lm, and −½∇²ψ − ψ/r =
  −ψ/(2n²) proved: the Laplacian by the rules' derivatives, the residual brought to zero by the normal
  form (`sym/normal.rs`: sums of products of whole powers and one exponential, one square root kept to
  its first power), a wrong energy refuted. The 3D scene (`solid/hydrogen.wgsl`) runs ψ as a program the
  CPU wrote from that tree (`sym/program.rs`: a stack machine; the scene's interpreter is the text
  `program::wgsl` writes, a test holds them together); `universe-app`'s GPU test runs it on the GPU
  against the CPU (within 2·10⁻⁷ of the largest |ψ|).
- **Forms as trees** (`sym/form.rs`): `formula(form, node, values, book)` is a node's formula in the
  symbols of the named nodes it reads, each with the dimension its type left; `rate` an integral's
  rate. A test reads every computed quantity of every formed lens this way and finds the run's value
  and the node's dimension.

## What came from the other three applications, as mechanisms

- **The parts at work in place** (the tower's idea): each part a lens runs is ringed in the picture where it
  is at work; zooming in passes through that place and zooming out comes back out of it. The glossary line
  under each equation, credited, is the tower's too.
- **Put it back together** (the forge's idea, turned into the reverse of taking away): **B** opens a lens
  with all its ingredients missing, its own and those of the parts it reaches inside (up to nine); the student
  puts them back with 1–9 or by pressing the rows under "made of", and the count of law rows that
  hold climbs; when all are back and every row holds, the lens is marked and the mark is kept between
  runs.
- **The lenses tour themselves** (the film's idea): **T** plays every lens in one film, level by level from
  mathematics up, from the lens shown on; each lens comes out of a lens it is built from (the zoom runs backwards out of the part),
  runs, loses an ingredient so that its law's light goes red, gets it back, and gives way to the next; a
  timeline at the foot shows the lenses around the playing one running in small, joined where one is built
  from the one before, with a bar a level for how far the film has come. Any key or click takes the controls.
- The scenes themselves: every distinct scene of the four that has a law of its own was rebuilt here on this
  application's own lenses (none is a second copy of a model already here), and their sources' pins and
  credits came with them.

## The lenses by level (534 lenses, 2091 built-from links)

Counted from the code (`universe-app --catalogue`): each lens with its key and its shelf (its branch of
mathematics, or its science). A kernel is built from nothing else; every other lens holds and runs the
lenses named after "built from". Every lens of mathematics, physics and chemistry passes the link gate; `gate::UNPROVEN`
lists lenses of biology and above whose held parts the gate cannot yet see read.

### mathematics (175)
- **Counting: one more** (`counting`, number and arithmetic) — a kernel; take away: one more
- **Addition: counting on** (`addition`, number and arithmetic) — built from: counting; take away: one more
- **Multiplication: adding again** (`multiplication`, number and arithmetic) — built from: addition; take away: counted on
- **Powers: multiplying again** (`power`, number and arithmetic) — built from: multiplication; take away: added again
- **Negative numbers: below zero** (`negatives`, number and arithmetic) — built from: addition; take away: a step back (adding −1), counted on
- **Fractions: equal parts** (`fractions`, number and arithmetic) — built from: multiplication; take away: one part, 1/q, added again
- **Division with remainder** (`division`, number and arithmetic) — built from: multiplication, negatives; take away: the opposite, added again
- **Primes and factors** (`primes`, number and arithmetic) — built from: division, power; take away: what is left, multiplied by itself
- **Greatest common divisor** (`common-divisor`, number and arithmetic) — built from: division, order; take away: its size, what is left
- **Order and absolute value** (`order`, number and arithmetic) — built from: negatives; take away: the opposite
- **Decimals and place value** (`decimals`, number and arithmetic) — built from: fractions, power; take away: multiplied again, one part
- **Ratio and proportion** (`ratio`, number and arithmetic) — built from: fractions; take away: parts taken
- **Real numbers: the line filled** (`real-numbers`, number and arithmetic) — built from: decimals, order; take away: the one added, its size
- **Roots: undoing a power** (`roots`, number and arithmetic) — built from: power, real-numbers; take away: to a real power, the last side, a/x(k)^(n−1); equation: nth-root
- **Letters for numbers** (`expressions`, algebra) — built from: multiplication, negatives, fractions; take away: b and c added (a negative c takes away), the product, the second piece, a·c, the opposite, the quotient; equation: distributive-property
- **A linear equation: undo each step** (`linear-equation`, algebra) — built from: fractions, negatives; take away: the opposite, one part
- **Arithmetic sequences** (`arithmetic-sequence`, algebra) — built from: expressions, addition; take away: the sum, multiplied out; equation: arithmetic-sequence
- **Inequalities** (`inequalities`, algebra) — built from: linear-equation, order; take away: which is less, a·x + b = c, undone
- **Two equations, two unknowns** (`linear-system`, algebra) — built from: expressions, linear-equation; take away: a·x + b = c, undone, multiplied out
- **Polynomials** (`polynomials`, algebra) — built from: expressions, power; take away: to a real power, multiplied out; equation: polynomial
- **Factoring** (`factoring`, algebra) — built from: polynomials, multiplication; take away: the product, the constant, r₁·r₂, the polynomial; equation: difference-of-squares
- **Rational expressions** (`rational-expressions`, algebra) — built from: fractions, polynomials; take away: the polynomial, one part; equation: rational-function
- **The quadratic: where a parabola meets zero** (`quadratic`, algebra) — built from: linear-equation, power, roots; take away: multiplied again, a·x + b = c, undone, the root, closed in on
- **A sequence: times a ratio** (`geometric`, algebra) — built from: expressions, power; take away: multiplied out, multiplied again; equation: geometric-sequence
- **Sums and induction** (`sums`, algebra) — built from: arithmetic-sequence, power; take away: the k-th term, to a real power; equation: summation
- **Fractional and negative powers** (`exponent-laws`, algebra) — built from: fractions, power, roots; take away: one part, the root, closed in on, to a real power; equation: rational-exponent
- **Choosing: arrangements and selections** (`choosing`, algebra) — built from: fractions, multiplication; take away: added again, one part; equation: combination
- **The binomial theorem** (`binomial-theorem`, algebra) — built from: choosing, polynomials, power; take away: the ways to choose, to a real power, the polynomial; equation: binomial-theorem
- **A function: input to output** (`function`, functions) — built from: expressions; take away: multiplied out; equation: function-notation
- **Graphs on axes** (`graph`, functions) — built from: function, negatives, ratio; take away: the opposite, the one over the other; equation: average-rate-of-change
- **Composition and inverse** (`inverse-function`, functions) — built from: function, linear-equation; take away: a·x + b = c, undone; equation: inverse-function
- **Lines: slope and intercept** (`line`, functions) — built from: graph, linear-equation; take away: a·x + b = c, undone; equation: slope
- **Polynomial functions** (`polynomial-function`, functions) — built from: graph, polynomials; take away: the polynomial; equation: polynomial-function
- **Shifting and stretching graphs** (`transformations`, functions) — built from: graph, negatives, order, power; take away: the opposite, multiplied by itself, its size
- **Exponential functions** (`exponential-function`, functions) — built from: exponent-laws, geometric, graph; take away: the root, to the m, times the ratio, n times; equation: exponential-function
- **Rational functions** (`rational-function`, functions) — built from: polynomial-function, rational-expressions; take away: the polynomial, top over bottom; equation: rational-function
- **Logarithms: undoing a power** (`log-function`, functions) — built from: exponential-function, inverse-function; take away: e to the x; equation: logarithm-definition
- **Logarithmic scales** (`log-scale`, functions) — built from: log-function, graph, decimals; take away: the point moved, the natural logarithm, the natural logarithm, the natural logarithm, the natural logarithm, the natural logarithm
- **Right triangles: Pythagoras** (`pythagoras`, trigonometry) — built from: power, roots; take away: multiplied by itself, multiplied by itself, the square root
- **The circle: π, arc and area** (`circle`, trigonometry) — built from: pythagoras, power, real-numbers; take away: the other side, the long side, multiplied again, multiplied by itself
- **Conic sections** (`conics`, trigonometry) — built from: circle, pythagoras, power, order, roots, polynomial-function; take away: multiplied by itself, the polynomial, the square root, the long side, its size, the circle's π
- **Angles and radians** (`radians`, trigonometry) — built from: ratio, circle; take away: the one over the other, the circle's π; equation: arc-length
- **Area grows as the square** (`spread`, trigonometry) — built from: circle, power, roots, order, cosine-tangent, sine, division; take away: the circle's π, what is left, multiplied by itself, the square root, the cosine, the sine, which is less
- **The sine: a turning vector** (`sine`, trigonometry) — built from: radians, function; take away: in radians; equation: sine-function
- **Cosine and tangent** (`cosine-tangent`, trigonometry) — built from: sine; take away: a quarter turn ahead, the sine
- **Trigonometric identities** (`identities`, trigonometry) — built from: cosine-tangent, pythagoras, sine; take away: the cosine, the sine, the turn's lift cos α sin β, the long side's square
- **Inverse trigonometric functions** (`inverse-trig`, trigonometry) — built from: inverse-function, cosine-tangent, pythagoras, sine; take away: the other side, the sine, the cosine, the input undone
- **Solving triangles** (`triangles`, trigonometry) — built from: identities, power, cosine-tangent, roots, inverse-trig, sine; take away: the cosine, the correction for the angle, multiplied by itself, the square root, the sine from the cosine, the angle back, the sine; equation: law-of-cosines
- **Polar coordinates** (`polar`, trigonometry) — built from: graph, cosine-tangent, inverse-trig, pythagoras, sine; take away: the cosine, the sine, the long side, the angle back; equation: polar-form
- **Superposition: two turning vectors add** (`superposition`, trigonometry) — built from: sine, identities, cosine-tangent, power, roots; take away: second vector, the cosine, the sine, the cosine of the difference, multiplied by itself, the square root
- **Complex numbers** (`complex`, trigonometry) — built from: polar, quadratic, order, roots; take away: b² − 4ac, which is less, the square root, i² = −1, the distance, read in polar
- **Multiplying complex numbers: turn and stretch** (`complex-product`, trigonometry) — built from: complex, radians, polar, power, roots, inverse-trig; take away: the point from r and θ, to a real power, i² = −1, its size squared, the square root, the angle back; equation: complex-product
- **Polar form and powers** (`complex-polar`, trigonometry) — built from: complex-product, identities, polar, power, sine, cosine-tangent, pythagoras; take away: the point from r and θ, multiplied again, the sine, the cosine, the sine of the sum, the long side; equation: de-moivre
- **Roots of unity** (`roots-of-unity`, trigonometry) — built from: roots, complex-polar, cosine-tangent, sine, sums; take away: a whole turn, the cosine, the sine, the angle added n times, the terms added; equation: complex-roots
- **A limit: approach and bound** (`limit`, calculus) — built from: order, power, real-numbers, function; take away: multiplied again, multiplied again; equation: limit-definition
- **Continuity** (`continuity`, calculus) — built from: limit, order, power; take away: multiplied by itself, which is less, the jump, the limit, approached; equation: continuity
- **The derivative: a small step** (`small-step`, calculus) — built from: limit, line, power; take away: along the line, to a real power, the limit, approached; equation: derivative
- **Product and quotient rules** (`derivative-rules`, calculus) — built from: power, small-step, polynomial-function; take away: to a real power, the polynomial, the rise over a small step; equation: product-rule
- **The tangent line approximates** (`linearization`, calculus) — built from: small-step, line, power; take away: to a real power, along the line; equation: linear-approximation
- **The number e** (`number-e`, calculus) — built from: limit, power, exponential-function, geometric; take away: to a real power, the limit, approached; equation: number-e-limit
- **The chain rule** (`chain-rule`, calculus) — built from: derivative-rules, power, limit, inverse-function; take away: multiplied by itself, to a real power, the power rule, the input undone; equation: chain-rule
- **Maxima, minima and the second derivative** (`extrema`, calculus) — built from: continuity, derivative-rules, power, small-step; take away: multiplied again, the falling term, the power rule, f as x is neared
- **Implicit differentiation** (`implicit`, calculus) — built from: chain-rule, power, derivative-rules, limit, small-step, cosine-tangent; take away: to a real power, the crossed term, the rise over a small step, the power rule, slope times slope; equation: implicit-differentiation
- **The mean value theorem** (`mean-value`, calculus) — built from: extrema, power; take away: to a real power, to a real power, to a real power, the chord, where it turns; equation: mean-value-theorem
- **L'Hôpital's rule** (`lhopital`, calculus) — built from: chain-rule, mean-value, power, derivative-rules, limit; take away: to a real power, to a real power, to a real power, to a real power, the power rule, slope times slope; equation: lhopital
- **Derivatives of sine and cosine** (`trig-derivatives`, calculus) — built from: small-step, identities, sine, cosine-tangent, limit; take away: the sine, the cosine, the sine of the sum
- **Newton's method** (`newton-method`, calculus) — built from: linearization, power, derivative-rules; take away: to a real power, the power rule, where the tangent crosses zero
- **Growth: steps become a curve** (`growth`, calculus) — built from: small-step, number-e, geometric; take away: moved on in small steps, in proportion to what is there, compounded in ever more steps; equation: exponential-growth
- **Time of growth: the logarithm** (`logarithm`, calculus) — built from: small-step, log-function, growth; take away: the natural logarithm, growing in proportion to itself; equation: logarithm
- **The integral: steps added up** (`accumulation`, calculus) — built from: small-step, sine, limit; take away: the sine, the wobble, added a step at a time; equation: riemann-sum
- **Trapezoids and Simpson's rule** (`numerical-integration`, calculus) — built from: accumulation, power, sums; take away: multiplied by itself, the terms added, the area added up; equation: simpsons-rule
- **The fundamental theorem of calculus** (`fundamental-theorem`, calculus) — built from: limit, accumulation, power, mean-value; take away: multiplied again, the area added up; equation: fundamental-theorem
- **Improper integrals** (`improper`, calculus) — built from: accumulation, continuity, fundamental-theorem, power, sums, limit; take away: to a real power, to a real power, the area added up, the terms added, f as x is neared; equation: improper-integral
- **Areas and volumes** (`area-volume`, calculus) — built from: accumulation, circle, fundamental-theorem, power, sums; take away: to a real power, the disc's area, the area added up, the terms added; equation: disk-method
- **Antiderivatives** (`antiderivatives`, calculus) — built from: logarithm, chain-rule, fundamental-theorem, power, trig-derivatives, sine, exponential-function, accumulation; take away: to a real power, the sine, e to the x, the area added up; equation: antiderivative
- **Integration by substitution** (`substitution`, calculus) — built from: antiderivatives, power, cosine-tangent, accumulation; take away: multiplied by itself, the cosine, the stretch g′(x), the area added up; equation: substitution
- **Integration by parts** (`by-parts`, calculus) — built from: antiderivatives, sine, accumulation; take away: the sine, the area added up, the sine's antiderivative, the area added up; equation: integration-by-parts
- **Partial fractions** (`partial-fractions`, calculus) — built from: antiderivatives, limit, rational-function, accumulation; take away: top over bottom, the limit, approached, the area added up; equation: partial-fractions
- **Limits of sequences** (`sequence-limit`, series) — built from: limit, order, geometric; take away: times the ratio, n times, its size
- **Geometric series** (`geometric-series`, series) — built from: sequence-limit, sums, power; take away: to a real power, the terms added; equation: geometric-series-sum
- **Convergence tests** (`convergence`, series) — built from: geometric-series, improper, power, sums; take away: to a real power, the terms added
- **Power series** (`power-series`, series) — built from: polynomial-function, convergence, power, sums; take away: to a real power, to a real power, the terms added
- **Taylor series** (`taylor`, series) — built from: derivative-rules, power-series, trig-derivatives, power, choosing, sums, growth; take away: the sine's j-th slope, to a real power, the orders of n things, the terms added, the power rule
- **How good an approximation is** (`remainder`, series) — built from: mean-value, taylor, sine, order, power, choosing; take away: the Taylor polynomial, the sine, its size, to a real power, the most a derivative of sin reaches
- **The binomial series** (`binomial-series`, series) — built from: taylor, binomial-theorem, power, sums, sequence-limit; take away: the j-th coefficient, to a real power, the terms added
- **Euler's formula** (`euler-formula`, series) — built from: taylor, complex-polar, choosing, sums; take away: the power by de Moivre, the orders of n things, the terms added
- **Vectors: arrows with components** (`vector`, vectors and matrices) — built from: pythagoras, cosine-tangent, sine, inverse-trig; take away: the cosine, the sine, the long side, the angle back; equation: vector-magnitude
- **Vectors added head to tail** (`vector-sum`, vectors and matrices) — built from: vector, cosine-tangent, sums; take away: the cosine, the arrow by its components, the terms added
- **The dot product** (`dot-product`, vectors and matrices) — built from: vector-sum, vector, identities; take away: the arrow by its components, up times up, the vectors added head to tail; equation: dot-product
- **Matrices: tables that act** (`matrix`, vectors and matrices) — built from: vector, vector-sum, linear-system; take away: the arrow by its components, the vectors added head to tail; equation: matrix-product
- **The cross product** (`cross-product`, vectors and matrices) — built from: dot-product, cosine-tangent, sine, roots; take away: the cosine, the sine, the upright component, the components' products added, the square root; equation: cross-product-magnitude
- **Gaussian elimination** (`elimination`, vectors and matrices) — built from: matrix, linear-equation, linear-system; take away: row 1 taken from row 2, row 2 taken from row 3, a·x + b = c, undone, the matrix acting; equation: row-echelon
- **Lines and planes in space** (`lines-planes`, vectors and matrices) — built from: line, dot-product, cosine-tangent, sine; take away: the sine, the cosine, the components' products added, along the line; equation: plane-equation
- **The matrix product: one map after another** (`matrix-product`, vectors and matrices) — built from: matrix, vector, inverse-function; take away: row 1 of A by row 2 of B, the arrow by its components, the matrix acting; equation: matrix-product
- **Linear maps: turn, stretch, shear** (`linear-map`, vectors and matrices) — built from: matrix-product, cosine-tangent, sine, vector, matrix; take away: the cosine, the sine, the stretch up, the shear, one map after another, the arrow by its components, the matrix acting
- **The determinant: how area scales** (`determinant`, vectors and matrices) — built from: linear-map; take away: the map, grown, m₁₂m₂₁ taken from m₁₁m₂₂; equation: determinant-2x2
- **Span, independence and basis** (`basis`, vectors and matrices) — built from: linear-map, elimination, vector; take away: the arrow by its components, the rows taken from each other
- **Eigenvalues and eigenvectors** (`eigen`, vectors and matrices) — built from: basis, determinant, roots, matrix, vector, quadratic; take away: how it scales an area, the square root, the matrix acting, the arrow by its components, the coordinates in the basis
- **The inverse and solving Ax = b** (`inverse-matrix`, vectors and matrices) — built from: determinant, elimination, vector, matrix, matrix-product; take away: how it scales an area, b moved and its sign turned, the arrow by its components, the matrix acting, the rows taken from each other, one map after another; equation: matrix-inverse
- **Orthogonal bases and projection** (`projection`, vectors and matrices) — built from: basis, dot-product, vector, matrix; take away: the arrow by its components, the components' products added, the coordinates in the basis, the matrix acting
- **Complex eigenvalues: rotation** (`complex-eigen`, vectors and matrices) — built from: eigen, determinant, roots, pythagoras, inverse-trig, cosine-tangent, sine, complex-polar; take away: the cosine, the sine, how it scales an area, the square root, the long side, the angle back
- **Diagonalizing a matrix** (`diagonalize`, vectors and matrices) — built from: eigen, inverse-matrix, vector, matrix, matrix-product, power; take away: the arrow by its components, the inverse, the matrix acting, multiplied again, one map after another
- **Least squares** (`least-squares`, vectors and matrices) — built from: inverse-matrix, projection, sums, power, sine, matrix; take away: the sine, multiplied by itself, the terms added, the inverse, the matrix acting
- **Symmetric matrices: the spectral theorem** (`spectral`, vectors and matrices) — built from: diagonalize, projection, pythagoras, inverse-trig, vector; take away: the long side, the angle back, the arrow by its components, the shadow on the line, Aⁿv by the eigenvalues
- **dy/dt = f: slopes everywhere** (`slope-field`, differential equations) — built from: small-step, sine, graph; take away: the sine, the pull back; equation: direction-field
- **Euler's method** (`euler-method`, differential equations) — built from: small-step, slope-field, linearization; take away: the slope where it is; equation: eulers-method
- **Separable equations** (`separable`, differential equations) — built from: small-step, slope-field, cosine-tangent, antiderivatives, logarithm; take away: the cosine, the y the rate grows with, ∫dy/y, a logarithm; equation: separable-equation
- **First-order linear equations** (`first-order-linear`, differential equations) — built from: small-step, separable, cosine-tangent, growth; take away: the cosine, the decay, grown; equation: first-order-linear
- **Better steps: Runge–Kutta** (`runge-kutta`, differential equations) — built from: small-step, slope-field, euler-method, taylor; take away: the slope where it is
- **The logistic: growth that fills its room** (`logistic`, differential equations) — built from: small-step, separable, growth; take away: crowding, growth; equation: logistic
- **The oscillator: a pull back to the middle** (`oscillator`, differential equations) — built from: small-step, power, euler-method, sine, trig-derivatives; take away: multiplied by itself, speed first in each step; equation: spring-period
- **The characteristic equation** (`characteristic`, differential equations) — built from: small-step, oscillator, power, roots, order, euler-formula, quadratic; take away: multiplied by itself, the damping, the pull back to the middle, its size, the square root; equation: characteristic-equation
- **Damping and driving** (`damped-driven`, differential equations) — built from: small-step, characteristic, oscillator, cosine-tangent, complex-product; take away: the cosine, the damping, the pull back to the middle, the damping in Z; equation: damped-driven
- **Systems of linear differential equations** (`linear-ode-systems`, differential equations) — built from: small-step, eigen, first-order-linear, matrix; take away: the matrix acting, the eigenvalues
- **The phase plane and stability** (`phase-plane`, differential equations) — built from: small-step, complex-eigen, linear-ode-systems, eigen, determinant, cosine-tangent, sine, linearization; take away: the sine, the damping, the cosine, how it scales an area, the eigenvalue that turns, the eigenvalues
- **A coin, thrown again and again** (`coin`, probability and statistics) — built from: counting, fractions; take away: one more, parts taken
- **Conditional chance and Bayes** (`conditional`, probability and statistics) — built from: coin, fractions; take away: a throw, positives without it; equation: conditional-probability
- **Expected value and variance** (`expectation`, probability and statistics) — built from: coin, sums, power; take away: a throw, the terms added, multiplied by itself; equation: expected-value
- **Covariance and correlation** (`covariance`, probability and statistics) — built from: coin, expectation, roots; take away: a throw, y following x, y's own scatter, the mean, the square root
- **Entropy: how spread chance is** (`entropy`, probability and statistics) — built from: coin, power, sums, log-function, expectation; take away: a throw, to a real power, the terms added, the natural logarithm, the surprise, the mean
- **A random walk** (`random-walk`, probability and statistics) — built from: coin, negatives, power, expectation; take away: random turns, a throw, the opposite, multiplied by itself, the mean
- **Many coins: the share settles** (`large-numbers`, probability and statistics) — built from: coin, expectation, limit, sequence-limit; take away: independent coins, a throw, the mean, the spread; equation: law-of-large-numbers
- **Chance hops between two states** (`two-state`, probability and statistics) — built from: coin, exponential, conditional, matrix-product, expectation; take away: the chance to end, a throw, a hop on, given off, a hop back, given on, the chance, given, a row carried by the matrix, the mean
- **Area by chance: darts at a circle** (`chance-area`, probability and statistics) — built from: coin, circle, power, large-numbers, expectation; take away: a throw, inside the circle, the mean so far, the mean, multiplied by itself
- **The binomial: balls through pegs** (`binomial`, probability and statistics) — built from: coin, random-walk, power, roots, choosing, binomial-theorem; take away: a throw, a step forward or back, multiplied by itself, the square root, the j-th coefficient, the ways to choose
- **Probability density: chance as area** (`density`, probability and statistics) — built from: coin, power, accumulation; take away: a throw, to a real power, the area added up
- **The exponential: many units ending** (`exponential`, probability and statistics) — built from: coin, growth, log-function, expectation, improper; take away: no memory: the same coin at every age, a throw, grown, the natural logarithm, the mean; equation: half-life
- **Poisson: counting steady chance** (`poisson`, probability and statistics) — built from: coin, exponential, expectation, power, taylor; take away: a throw, a wait drawn, the mean, to a real power, multiplied by itself
- **The Gaussian: where many walkers get to** (`gaussian`, probability and statistics) — built from: coin, random-walk, power, expectation, density, exponential-function, roots, log-function, cosine-tangent; take away: independent walkers, a throw, a step forward or back, multiplied by itself, the spread, a throw, the natural logarithm, the square root, the cosine; equation: normal-distribution
- **The means of samples gather** (`sample-means`, probability and statistics) — built from: coin, sums, expectation, large-numbers, roots, gaussian; take away: independent samples, a throw, the terms added, the spread, the mean so far, the mean, the square root, the bell's height, the mean
- **An interval round a sample's mean** (`confidence`, probability and statistics) — built from: sample-means, roots, order; take away: the sample's mean, the square root, the reach z·σ/√n, its size
- **The top scorers fall back** (`regression`, probability and statistics) — built from: gaussian, covariance, expectation, roots, power; take away: a draw of the bell, the first day's luck, multiplied by itself, the square root, the covariance, the mean
- **Testing a hypothesis** (`hypothesis-test`, probability and statistics) — built from: coin, sums, roots, confidence; take away: a throw, the terms added, the square root, the interval holds it
- **Chance meetings and their rate equations** (`mass-action`, probability and statistics) — built from: small-step, euler-method, first-order-linear, coin; take away: an A meets a B, a throw, U < p, k·A·B; equation: second-order-rate
- **Sensitivity, specificity and predictive value** (`diagnostic-tests`, statistics) — built from: coin, conditional, ratio; take away: a throw, the chance, given, the one over the other; equation: positive-predictive-value
- **Describing data: centre and spread** (`descriptive-statistics`, statistics) — built from: gaussian, expectation, power, roots, order; take away: a draw of the bell, the mean, multiplied by itself, the square root, its size; equation: sample-standard-deviation
- **Odds ratio and relative risk** (`odds-risk`, statistics) — built from: coin, conditional, ratio, log-function; take away: a throw, the chance, given, the one over the other, the natural logarithm; equation: odds-ratio
- **The standard error of a mean** (`standard-error`, statistics) — built from: sample-means, descriptive-statistics, roots, power, expectation; take away: the sample's mean, the mean, multiplied by itself, the sample's spread, the square root; equation: standard-error
- **Bias: samples that lean** (`selection-bias`, statistics) — built from: sample-means, coin, sums, expectation; take away: the sample's mean, the mean, a throw, the terms added
- **A p-value: how surprising the data are** (`p-value`, statistics) — built from: hypothesis-test, density, accumulation, gaussian, order, roots, expectation; take away: the square root, a draw of the bell, its size, the bell's height, the chance, an area, the area added up, the claim rejected, the mean
- **Student's t-test** (`t-test`, statistics) — built from: standard-error, p-value, sample-means, descriptive-statistics, gaussian, sums, power, order, accumulation, expectation; take away: a draw of the bell, the sample's mean, multiplied by itself, the terms added, the sample's spread, the standard error, its size, multiplied by itself, to a real power, the area added up, the chance of one as far, the mean; equation: t-statistic
- **Chi-square: observed against expected counts** (`chi-square`, statistics) — built from: binomial, power, sums, p-value, coin, exponential-function, expectation; take away: a throw, the terms added, the binomial's chance, multiplied by itself, e to the x, the chance of one as far, the mean; equation: chi-square-statistic
- **Type I and II errors, and power** (`errors-power`, statistics) — built from: hypothesis-test, p-value, gaussian, roots, order, expectation; take away: the square root, a draw of the bell, the claim rejected, a draw of the bell, its size, the bell's height, the chance of one as far, the chance of one as far, the mean
- **Markov chains: chance moving between states** (`markov-chain`, statistics) — built from: two-state, matrix-product, large-numbers, random-walk, coin, expectation; take away: a throw, the next state, a step forward or back, the mean, a row carried by the matrix, the mean so far; equation: markov-step
- **Where a Markov chain settles** (`stationary`, statistics) — built from: markov-chain, eigen, two-state, random-walk, large-numbers, coin, expectation; take away: a throw, the next state, a step forward or back, the next state, the mean, the mean so far; equation: stationary-distribution
- **The regression line** (`regression-line`, statistics) — built from: least-squares, covariance, line, coin, expectation; take away: a throw, the nearest line, the covariance, along the line, the spread; equation: regression-line
- **Confounding: a third thing behind both** (`confounding`, statistics) — built from: conditional, covariance, regression-line, coin; take away: a throw, the chance, given, the covariance, the regression line's slope
- **Graphs and networks: vertices and edges** (`network`, networks) — built from: counting, matrix; take away: the matrix acting, counted; equation: handshaking
- **Walks on a network: powers of its matrix** (`network-paths`, networks) — built from: network, matrix-product; take away: the network's matrix, a row carried by the matrix
- **Shortest paths** (`shortest-path`, networks) — built from: network, order; take away: the network's matrix, which is less
- **A random walk on a network** (`network-walk`, networks) — built from: network, markov-chain, expectation, coin; take away: the network's matrix, a throw, the next state, the mean
- **Partial derivatives** (`partial-derivative`, vector calculus) — built from: vector, chain-rule, sine, cosine-tangent; take away: the sine, the cosine, the slope along x, the slope along y
- **Divergence** (`divergence`, vector calculus) — built from: partial-derivative, accumulation, vector, sine; take away: the sine, the slope along one axis, the area added up
- **Double and triple integrals** (`multiple-integral`, vector calculus) — built from: fundamental-theorem, accumulation, area-volume, sine; take away: the sine, the area added up
- **The gradient** (`gradient`, vector calculus) — built from: partial-derivative, dot-product, vector, power, exponential-function, pythagoras; take away: multiplied by itself, e to the x, the slope along one axis, the long side, the arrow by its components, the components' products added
- **Curl** (`curl`, vector calculus) — built from: small-step, cross-product, accumulation, partial-derivative, sine; take away: the sine, the slope along one axis, the area added up, half the curl
- **The Laplacian** (`laplacian`, vector calculus) — built from: divergence, gradient, partial-derivative, vector, accumulation, sine, power; take away: the sine, multiplied by itself, the slope along one axis, the field spreading out, the arrow by its components, the area added up
- **Line integrals** (`line-integral`, vector calculus) — built from: accumulation, gradient, vector, partial-derivative, dot-product; take away: the arrow by its components, the slope along one axis, the push out, the components' products added, the area added up; equation: vector-line-integral
- **Surface integrals and flux** (`flux`, vector calculus) — built from: cross-product, multiple-integral, partial-derivative, dot-product, accumulation, roots, sine, cosine-tangent; take away: the sine, the cosine, the slope along one axis, the cross product, the components' products added, the area added up, the square root
- **The divergence theorem** (`divergence-theorem`, vector calculus) — built from: divergence, flux, accumulation, sine; take away: the sine, the field spreading out, the area added up, the field through the surface; equation: greens-theorem-flux
- **Stokes' theorem** (`stokes`, vector calculus) — built from: curl, flux, line-integral, accumulation, sine; take away: the sine, the field turning round, the area added up, the field along the path, the field through the surface; equation: greens-theorem-circulation
- **Conservative fields and potentials** (`potential`, vector calculus) — built from: curl, gradient, line-integral, partial-derivative, accumulation, sine, cosine-tangent; take away: the sine, the cosine, the field turning round, the slope along one axis, the field along the path, the area added up; equation: line-integral-fundamental
- **Polar, cylindrical and spherical integrals** (`change-coordinates`, vector calculus) — built from: determinant, multiple-integral, polar, partial-derivative, accumulation, power, roots, exponential-function; take away: multiplied by itself, e to the x, the square root, the area added up, the point from r and θ, the slope along one axis, how it scales an area; equation: change-of-variables
- **Fourier: turning vectors make a square** (`fourier`, Fourier and PDEs) — built from: sums, sine, cosine-tangent, superposition, antiderivatives, trig-derivatives; take away: the sine, the cosine, the terms added
- **Functions as vectors** (`orthogonal-functions`, Fourier and PDEs) — built from: accumulation, fourier, projection, sine; take away: the sine, the area added up
- **The wave equation: pieces pulled by neighbours** (`wave-equation`, Fourier and PDEs) — built from: small-step, oscillator, partial-derivative, laplacian, power, exponential-function; take away: multiplied by itself, e to the x, below its neighbours' mean, the pull back to the middle
- **The heat equation** (`heat-equation`, Fourier and PDEs) — built from: small-step, laplacian, first-order-linear, fourier, sums, sine, cosine-tangent; take away: the cosine, the sine, the terms added, below its neighbours' mean
- **The diffusion equation: walkers spread as heat does** (`diffusion-equation`, Fourier and PDEs) — built from: coin, gaussian, heat-equation, division, expectation; take away: a throw, the whole part, the mean
- **Separation of variables** (`separation`, Fourier and PDEs) — built from: characteristic, fourier, heat-equation, wave-equation, sums, sine, cosine-tangent, exponential-function, power; take away: the sine, multiplied by itself, the cosine, e to the x, the terms added
- **Legendre polynomials** (`legendre`, Fourier and PDEs) — built from: polynomial-function, orthogonal-functions, laplacian, choosing; take away: the ways to choose, the polynomial
- **Laguerre polynomials** (`laguerre`, Fourier and PDEs) — built from: orthogonal-functions, growth, power, choosing, sums; take away: the ways to choose, to a real power, the terms added, grown
- **Spherical harmonics** (`spherical-harmonics`, Fourier and PDEs) — built from: change-coordinates, laplacian, legendre, polynomial-function, choosing, power, sums, cosine-tangent; take away: the cosine, the ways to choose, the orders of n things, to a real power, the terms added, the turn about the axis
- **The Fourier transform** (`fourier-transform`, Fourier and PDEs) — built from: improper, euler-formula, orthogonal-functions; take away: e to the iθ, the functions' inner product
- **Laplace's equation** (`laplace-equation`, Fourier and PDEs) — built from: small-step, laplacian, separation, sine; take away: the sine, below its neighbours' mean
- **The discrete Fourier transform** (`discrete-fourier`, Fourier and PDEs) — built from: matrix, fourier-transform, roots-of-unity, sine, cosine-tangent, sums; take away: the cosine, the sine, the second wave, turned k times, the terms added

### physics (205)
- **Quantities: a number times a unit** (`quantities`, kinematics) — built from: ratio, decimals, multiplication; take away: the one over the other, the product
- **Dimensions: only like adds to like** (`dimensions`, kinematics) — built from: small-step, roots, quantities, fractions; take away: the square root, the quotient, a number times a unit
- **Position and displacement** (`position`, kinematics) — built from: vector, vector-sum, pythagoras, quantities; take away: a number times a unit, a number times a unit, the arrow by its components, the vectors added head to tail, the long side
- **Velocity: how fast the place changes** (`velocity`, kinematics) — built from: small-step, vector, position, dimensions, line; take away: the arrow by its components; equation: average-velocity
- **Acceleration: how fast the velocity changes** (`acceleration`, kinematics) — built from: small-step, velocity, derivative-rules
- **Relative motion: frames that move** (`relative-motion`, kinematics) — built from: small-step, velocity, vector-sum; take away: the boat's velocity across, the vectors added head to tail
- **Going round: uniform circular motion** (`circular-motion`, kinematics) — built from: small-step, vector, power, sine, velocity, acceleration, trig-derivatives, radians; take away: the arrow by its components, multiplied by itself; equation: centripetal-acceleration
- **Motion at a constant acceleration** (`constant-acceleration`, kinematics) — built from: small-step, acceleration, accumulation, antiderivatives, quadratic; take away: the velocity's rate of change; equation: constant-acceleration
- **Free fall** (`free-fall`, kinematics) — built from: small-step, constant-acceleration, roots, quadratic; take away: a steady acceleration, down; equation: free-fall
- **A thrown ball** (`projectile`, kinematics) — built from: small-step, vector, pythagoras, cosine-tangent, sine, free-fall, relative-motion, quadratic; take away: the arrow by its components, gravity, the long side; equation: projectile-range
- **Force: a push or a pull, a vector** (`force`, forces) — built from: small-step, vector, vector-sum, acceleration; take away: the arrow by its components, the vectors added head to tail, the velocity's rate of change
- **Inertia: Newton's first law** (`newton-first`, forces) — built from: small-step, vector-sum, force, velocity; take away: the push back, the force felt, the vectors added head to tail
- **F = ma: Newton's second law** (`newton-second`, forces) — built from: small-step, vector-sum, acceleration, newton-first, euler-method; take away: the vectors added head to tail, the velocity's rate of change, the place carried on by the velocity; equation: newtons-second-law
- **Action and reaction: Newton's third law** (`newton-third`, forces) — built from: small-step, vector, newton-second, negatives; take away: the arrow by its components, the opposite, the force over the mass, the force over the mass
- **Weight: mass times g** (`weight`, forces) — built from: small-step, multiplication, newton-second, free-fall; take away: the product, the force over the mass; equation: weight
- **Normal force and tension** (`normal-tension`, forces) — built from: small-step, weight, vector-sum, newton-second, newton-third; take away: the box's weight, the bag's weight, the vectors added head to tail, the vectors added head to tail, the force over the mass, the force over the mass, the push back, as hard
- **Free-body diagrams: the forces added** (`free-body`, forces) — built from: small-step, weight, vector, linear-system, vector-sum, cosine-tangent, normal-tension; take away: the box's weight, the arrow by its components, the vectors added head to tail, both equations solved
- **Hooke's law: a spring's pull** (`hooke`, forces) — built from: small-step, position, force, line, negatives; take away: the displacement, the opposite, the opposite, the force felt; equation: hookes-law
- **Friction: static and kinetic** (`friction`, forces) — built from: small-step, normal-tension, order, inequalities; take away: the support's push, while at most, which is less; equation: static-friction
- **A block on a ramp** (`ramp`, forces) — built from: small-step, vector-sum, vector, free-body, friction, sine, cosine-tangent; take away: rubbing, the forces added head to tail; equation: kinetic-friction
- **Two weights over a pulley** (`pulley`, forces) — built from: small-step, vector-sum, free-body, linear-system, roots; take away: the string, the forces added head to tail
- **Drag: a force that grows with speed** (`drag`, forces) — built from: small-step, power, newton-second, first-order-linear; take away: multiplied by itself, the force over the mass, driven, and pulled back; equation: drag-force
- **A falling body reaches its terminal speed** (`terminal-speed`, forces) — built from: small-step, drag, weight, roots, limit; take away: its weight, the air's drag; equation: terminal-velocity
- **The force that bends a path round** (`centripetal-force`, forces) — built from: small-step, power, roots, pythagoras, newton-second, inverse-trig, vector, circular-motion, radians; take away: multiplied by itself, the square root, the long side, the cord, the arc over the radius, the force over the mass, the angle back, the arrow by its components, the acceleration toward the middle; equation: centripetal-force
- **Work: force along the way** (`work`, energy and momentum) — built from: small-step, vector, force, dot-product, accumulation, position, line-integral; take away: the arrow's part, the force felt, the components' products added; equation: work
- **Kinetic energy: the work–energy theorem** (`kinetic-energy`, energy and momentum) — built from: small-step, power, newton-second, work, antiderivatives, chain-rule; take away: the force over the mass, the work done, multiplied by itself; equation: kinetic-energy
- **Potential energy** (`potential-energy`, energy and momentum) — built from: small-step, weight, sine, work, dot-product, potential, gradient, line-integral; take away: the sine, the crate's weight, the work done, the components' products added; equation: gravitational-potential-energy
- **The energy a spring keeps** (`spring-energy`, energy and momentum) — built from: small-step, hooke, newton-second, power, kinetic-energy, potential-energy, antiderivatives; take away: the spring's pull, −k·x, the force over the mass, multiplied by itself, the energy of motion, the energy kept against the force; equation: spring-potential-energy
- **Energy conserved** (`energy-conservation`, energy and momentum) — built from: small-step, addition, kinetic-energy, potential-energy, fundamental-theorem; take away: the energy of motion, the energy of height, the sum; equation: mechanical-energy
- **A bead on a hilly track** (`hilly-track`, energy and momentum) — built from: small-step, cosine-tangent, power, roots, graph, energy-conservation; take away: the track's smoothness
- **Equilibrium and stability in a potential well** (`potential-well`, energy and momentum) — built from: small-step, power, roots, potential-energy, taylor, extrema, linearization; take away: multiplied by itself, the well's slope, downhill, the square root, the energy kept against the force
- **Mechanical power: work a second** (`mechanical-power`, energy and momentum) — built from: small-step, vector, dot-product, work; take away: the arrow by its components, the components' products added, the work done; equation: power
- **Energy lost to friction** (`dissipation`, energy and momentum) — built from: small-step, friction, newton-second, kinetic-energy, energy-conservation, accumulation; take away: the rubbing, μ·N, the force over the mass, the energy of motion, motion and heat together, what the total leaves it
- **Momentum** (`momentum`, energy and momentum) — built from: small-step, newton-second, vector; take away: the force over the mass, the arrow by its components; equation: momentum
- **Impulse: a force over a time** (`impulse`, energy and momentum) — built from: small-step, sine, newton-second, momentum, accumulation, fundamental-theorem; take away: the sine, the force over the mass, the mass times the velocity; equation: impulse
- **Momentum conserved** (`momentum-conservation`, energy and momentum) — built from: small-step, newton-third, newton-second, momentum, vector-sum; take away: the push back, as hard, the force over the mass, the force over the mass, the mass times the velocity, the vectors added head to tail; equation: momentum-conservation
- **Two carts meet** (`carts`, energy and momentum) — built from: small-step, vector-sum, momentum-conservation, kinetic-energy, linear-system, quadratic; take away: the spring bumper, the momenta added head to tail; equation: elastic-collision
- **Collisions: momentum handed on** (`collisions`, energy and momentum) — built from: vector-sum, kinetic-energy, dot-product, roots, momentum-conservation, random-walk; take away: elastic bounce, momentum handed on
- **The centre of mass** (`centre-of-mass`, energy and momentum) — built from: small-step, newton-second, newton-third, vector-sum, sums, multiple-integral, momentum-conservation; take away: the force over the mass, the push back, as hard, the force over the mass, the vectors added head to tail; equation: centre-of-mass
- **A rocket: mass thrown back** (`rocket`, energy and momentum) — built from: small-step, newton-second, logarithm, separable, momentum-conservation; take away: the momentum handed to the exhaust each second, the force over the mass; equation: rocket-equation
- **Angle, angular speed and angular acceleration** (`angular-motion`, rotation) — built from: small-step, circular-motion, circle, radians; take away: the acceleration toward the middle
- **Torque: a force's turn** (`torque`, rotation) — built from: vector, force, position, cross-product, sine; take away: the arrow by its components, the force felt, the displacement, the cross product; equation: torque
- **Static equilibrium: a seesaw balances** (`seesaw`, rotation) — built from: small-step, torque, moment-of-inertia, free-body, linear-system; take away: the left mass, the turnings
- **Moment of inertia** (`moment-of-inertia`, rotation) — built from: angular-motion, power, sums, kinetic-energy, area-volume, multiple-integral; take away: the turning at the rim, multiplied by itself, the terms added, the energy of motion, multiplied by itself, multiplied by itself; equation: moment-of-inertia
- **Torque turns: τ = Iα** (`rotational-second-law`, rotation) — built from: small-step, torque, moment-of-inertia, angular-motion, newton-second; take away: the turning, r × F, the resistance to turning, k·m·r², the turning at the rim; equation: rotational-second-law
- **Angular momentum and its conservation** (`angular-momentum`, rotation) — built from: small-step, pythagoras, inverse-trig, vector, newton-second, momentum, cross-product, torque, rotational-second-law; take away: the long side, the angle back, the arrow by its components, the force over the mass, the mass times the velocity, the cross product, the turning, r × F, the turning, L's rate of change; equation: angular-momentum
- **Rolling: energy in turning and going** (`rolling`, rotation) — built from: small-step, moment-of-inertia, power, sine, kinetic-energy, energy-conservation, addition; take away: the resistance to turning, k·m·r², multiplied by itself, the sine, the energy of motion, multiplied by itself, the sum, what the total leaves it; equation: rotational-kinetic-energy
- **A spinning top precesses** (`precession`, rotation) — built from: small-step, moment-of-inertia, angular-momentum, pythagoras, cross-product; take away: the resistance to turning, k·m·r², the angular momentum, I·ω, the long side, the cross product
- **The inertia tensor and its principal axes** (`inertia-tensor`, rotation) — built from: vector, moment-of-inertia, eigen, inverse-trig, matrix, order, angular-momentum, spectral; take away: the arrow by its components, the resistance to turning, k·m·r², the eigenvalues, the angle back, the matrix acting, its size
- **Newton's law of gravitation** (`universal-gravitation`, gravitation) — built from: power, vector, newton-second, centripetal-force, rational-function; take away: multiplied by itself, the arrow by its components, the force over the mass; equation: newton-gravitation
- **The gravitational field** (`gravitational-field`, gravitation) — built from: pythagoras, universal-gravitation, inverse-trig, vector, vector-sum, gradient; take away: the long side, the first star's pull, GM/r², the angle back, the arrow by its components, the angle back, the vectors added head to tail
- **Gravitational potential energy and escape** (`gravitational-potential`, gravitation) — built from: small-step, roots, power, gravitational-field, improper, potential, potential-energy; take away: the square root, the field, back along the line to the mass, multiplied by itself; equation: escape-velocity
- **A sphere pulls as if from its centre** (`shell-theorem`, gravitation) — built from: sine, cosine-tangent, power, roots, sums, gravitational-field, multiple-integral, divergence-theorem, change-coordinates; take away: the sine, the cosine, multiplied by itself, the square root, the terms added, the field, back along the line to the mass
- **A planet keeps Kepler's time** (`orbit`, gravitation) — built from: small-step, universal-gravitation, roots, pythagoras, inverse-trig, vector, angular-momentum, gravitational-potential, conics, polar, euler-method; take away: the long side, the sun's pull, GM/r², the square root, the angle back, the arrow by its components; equation: kepler-third
- **Simple harmonic motion** (`simple-harmonic`, oscillations) — built from: small-step, hooke, newton-second, roots, oscillator, trig-derivatives; take away: the spring's pull, −k·x, the force over the mass, the square root, the swing, the cosine's slope; equation: spring-period
- **Energy in an oscillation** (`oscillation-energy`, oscillations) — built from: small-step, kinetic-energy, spring-energy, power, simple-harmonic, identities; take away: the swing's rate, √(k/m), the energy of motion, the energy the spring keeps, cos² + sin², multiplied by itself
- **A mass hung on a spring** (`hanging-spring`, oscillations) — built from: small-step, weight, hooke, newton-second, simple-harmonic; take away: the weight, m·g, the spring's pull, −k·x, the force over the mass, the swing's rate, √(k/m); equation: spring-period
- **A pendulum: wide swings and small** (`pendulum`, oscillations) — built from: small-step, oscillator, simple-harmonic, sine, linearization, taylor, weight, angular-motion; equation: pendulum-period
- **Coupled oscillators: normal modes** (`coupled`, oscillations) — built from: small-step, hooke, eigen, simple-harmonic, superposition, linear-ode-systems; take away: the spring's pull, −k·x, the eigenvalues, the swing's rate, √(k/m)
- **A swinging body: the physical pendulum** (`physical-pendulum`, oscillations) — built from: small-step, moment-of-inertia, pendulum; take away: the resistance to turning, k·m·r², the pendulum's pull, −(g/L)·sin θ; equation: physical-pendulum
- **Damped oscillations** (`damped`, oscillations) — built from: small-step, simple-harmonic, damped-driven, newton-second, characteristic, growth; take away: the swing's rate, √(k/m), the drag on the swing, the force over the mass, how fast the swing dies, grown
- **Resonance: a spring pushed in rhythm** (`resonance`, oscillations) — built from: oscillator, sine, cosine-tangent, damped-driven, complex-product; take away: drag, the push in rhythm
- **Density and pressure** (`density-pressure`, fluids) — built from: weight, fractions, force, ratio; take away: the quotient, the block's weight, m·g, the force felt; equation: pressure-definition
- **Pressure grows with depth** (`depth`, fluids) — built from: small-step, density-pressure, accumulation, weight, line; take away: the air above
- **Pascal's principle: the hydraulic press** (`hydraulic-press`, fluids) — built from: small-step, power, density-pressure, depth, ratio; take away: multiplied by itself, the pressure, F/A, the column's weight, ρ·g·h, the one over the other; equation: pascal-principle
- **Flow: what goes in comes out** (`flow-continuity`, fluids) — built from: small-step, power, flux, velocity, density-pressure; take away: multiplied by itself, the field through the surface, what goes in comes out; equation: flow-continuity
- **Bernoulli's equation** (`bernoulli`, fluids) — built from: small-step, addition, power, flow-continuity, depth, energy-conservation, line-integral; take away: multiplied by itself, what goes in comes out, Q/A, the column's weight, ρ·g·h, the sum, what the total leaves it; equation: bernoulli
- **A liquid in a pipe** (`pipe-flow`, fluids) — built from: small-step, viscosity, power, multiple-integral, depth; take away: the viscosity a unit of mass, η/ρ, multiplied by itself, the column's weight, ρ·g·h; equation: poiseuille
- **A liquid speeds through a narrow place** (`venturi`, fluids) — built from: small-step, bernoulli, ratio, cosine-tangent, power; take away: the narrowing; equation: bernoulli
- **A tank empties through a hole** (`draining-tank`, fluids) — built from: small-step, bernoulli, separable; take away: the level's fall slowing it; equation: bernoulli
- **Viscosity: layers dragging layers** (`viscosity`, fluids) — built from: small-step, partial-derivative, ratio; take away: the one over the other, the slope along one axis; equation: viscosity
- **The Navier–Stokes equation** (`navier-stokes`, fluids) — built from: small-step, viscosity, laplacian, partial-derivative, gradient; take away: the viscosity a unit of mass, η/ρ, below its neighbours' mean, the climb, axis by axis
- **A block finds its level** (`buoyancy`, fluids) — built from: small-step, depth, area-volume; take away: the liquid's push; equation: buoyancy
- **Surface tension** (`surface-tension`, fluids) — built from: power, density-pressure, area-volume, potential-energy; take away: multiplied by itself, the pressure, F/A
- **Temperature and thermal equilibrium** (`temperature`, heat) — built from: small-step, line, first-order-linear; take away: along the line, driven, and pulled back
- **Thermal expansion** (`thermal-expansion`, heat) — built from: small-step, temperature, linearization; take away: heat from the warmer to the colder; equation: thermal-expansion
- **Heat radiated: the Stefan–Boltzmann law** (`thermal-radiation`, heat) — built from: small-step, power, temperature; take away: the kelvin scale, multiplied by itself, multiplied by itself; equation: stefan-boltzmann
- **Heat and heat capacity** (`heat-capacity`, heat) — built from: small-step, work, linear-equation, temperature; take away: the heater, the work done, a·x + b = c, undone, heat from the warmer to the colder; equation: specific-heat
- **Latent heat: melting and boiling** (`phase-change`, heat) — built from: small-step, heat-capacity, order, linear-equation; take away: the heat a kelvin takes, m·c, its size, a·x + b = c, undone; equation: latent-heat
- **A gas finds its speeds** (`gas-speeds`, heat) — built from: collisions, roots, gaussian, density, random-walk, temperature; take away: collisions between molecules; equation: maxwell-boltzmann
- **Pressure: a gas pushing on its lid** (`pressure`, heat) — built from: gas-speeds, momentum, expectation, density-pressure, large-numbers; take away: thermal motion; equation: ideal-gas
- **Squeezing a gas warms it** (`adiabatic`, heat) — built from: pressure, equipartition, logarithm, exponential-function, separable, exponent-laws, first-law; take away: the lid's motion, collisions between molecules
- **Heat: hot and cold come to one temperature** (`thermal-contact`, heat) — built from: collisions, heat-capacity, expectation; take away: collisions between molecules
- **How often molecules meet** (`meetings`, heat) — built from: gas-speeds, poisson, exponential; take away: collisions between molecules
- **Equipartition: energy shared among the motions** (`equipartition`, heat) — built from: gas-speeds, roots, expectation, gaussian, density; take away: collisions between molecules
- **Brownian motion: specks kicked by water** (`diffusion`, heat) — built from: random-walk, equipartition, roots, gaussian, density, diffusion-equation; take away: thermal kicks
- **A gas spreads into the empty half** (`spreading-gas`, heat) — built from: random-walk, entropy, binomial, pressure, large-numbers; take away: the opening between the halves, the molecules' random steps
- **The first law: heat, work and internal energy** (`first-law`, heat) — built from: small-step, pressure, line-integral, work, heat-capacity, energy-conservation, accumulation; take away: the gas's volume, n·R·T/p, the field along the path, the work done, the heat a kelvin takes, m·c, what the total leaves it; equation: first-law
- **Flow through a layer** (`fick`, heat) — built from: random-walk, gradient, diffusion, diffusion-equation; take away: the walkers' random steps
- **Heat conducted through a wall** (`conduction`, heat) — built from: small-step, fick, heat-capacity, heat-equation; take away: Fick's flow down the difference
- **Heat engines and Carnot's cycle** (`heat-engine`, heat) — built from: small-step, adiabatic, division, log-function, first-law, ratio, exponential-function, accumulation; take away: the adiabat's squeeze, (T_h/T_c)^(3/2), what is left, the natural logarithm, e to the x, the heat left after the work, warming it; equation: carnot-efficiency
- **A hot block cools through a bar** (`cooling`, heat) — built from: fick, small-step, conduction, first-order-linear, growth; take away: the bar
- **Entropy and the second law** (`second-law`, heat) — built from: small-step, conduction, logarithm, accumulation, heat-engine; take away: the heat the bar conducts, G·ΔT
- **Entropy counts the ways: S = k ln W** (`boltzmann-entropy`, heat) — built from: spreading-gas, choosing, log-function, entropy, second-law; take away: the molecules' random steps
- **The Boltzmann factor: chance falls with energy** (`boltzmann-factor`, heat) — built from: choosing, boltzmann-entropy, exponential-function, density, expectation, potential-energy; take away: the ways to choose, the temperature S = k ln W gives, e to the x; equation: boltzmann
- **The partition function** (`partition-function`, heat) — built from: boltzmann-factor, power, sums, log-function, geometric-series; take away: the Boltzmann factor, e^(−E/kT), to a real power, the terms added, the natural logarithm
- **Grains settle in water** (`settling`, heat) — built from: random-walk, boltzmann-factor, weight, buoyancy; take away: thermal kicks, the grains' weight; equation: boltzmann
- **Free energy: energy against entropy** (`helmholtz`, heat) — built from: log-function, partial-derivative, partition-function, extrema; take away: the natural logarithm, the slope along one axis, the partition function, Σ e^(−nε/kT); equation: helmholtz-energy
- **A travelling wave** (`wave-motion`, waves and sound) — built from: sine, simple-harmonic, wave-equation, transformations; take away: the sine, pulled by its neighbours; equation: wave-speed
- **Interference: waves add** (`interference`, waves and sound) — built from: pythagoras, wave-motion, superposition, identities; take away: the long side, the travelling wave, A·sin 2π(x/λ − f·t), the other waves added
- **Sound: a wave of pressure** (`sound-waves`, waves and sound) — built from: small-step, roots, wave-equation, density-pressure; take away: the square root, the clap, the density, m/V, pulled by its neighbours
- **The speed of a wave on a string** (`string-wave`, waves and sound) — built from: small-step, roots, newton-second, wave-equation, partial-derivative; take away: the square root, the flick, pulled by its neighbours, the force over the mass
- **A wave as a sum of sines** (`wave-spectrum`, waves and sound) — built from: sine, fourier, discrete-fourier; take away: the sine, the square wave's turning vectors
- **Dispersion: group and phase velocity** (`dispersion`, waves and sound) — built from: roots, cosine-tangent, identities, interference, taylor, fourier-transform, pythagoras; take away: the square root, the cosine
- **A string finds its standing waves** (`standing-wave`, waves and sound) — built from: wave-equation, string-wave, sine, interference, separation; take away: the string's wave speed, √(T/μ), the turns apart, 2π·Δr/λ; equation: standing-wave
- **A pipe closed at one end rings** (`closed-pipe`, waves and sound) — built from: wave-equation, standing-wave, sound-waves, separation; take away: the open end, the neighbours' pull; equation: closed-pipe
- **Energy and intensity of a wave** (`wave-energy`, waves and sound) — built from: string-wave, wave-motion, partial-derivative, power, accumulation, oscillation-energy; take away: the string's wave speed, √(T/μ), the travelling wave, A·sin 2π(x/λ − f·t), the slope along one axis, multiplied by itself, the area added up; equation: intensity
- **An echo from inside the body** (`echo`, waves and sound) — built from: wave-equation, exponential-function, ratio, sound-waves; take away: the neighbours' pull
- **A siren driving past** (`doppler`, waves and sound) — built from: sine, sound-waves, relative-motion, rational-function; take away: the siren's turning; equation: doppler
- **Two notes beating** (`beats`, waves and sound) — built from: superposition, identities, interference; take away: the second note
- **Sound fades with distance** (`sound`, waves and sound) — built from: poisson, roots, cosine-tangent, sine, dot-product, log-function, area-volume; take away: spreading every way, each packet's way by chance; equation: decibel
- **Electric charge, conserved and counted** (`electric-charge`, electrostatics and circuits) — built from: small-step, addition, division, counting, negatives, quantities; take away: the whole times, counted, the opposite, a number times a unit, the sum
- **Current: charge a second** (`electric-current`, electrostatics and circuits) — built from: small-step, power, vector, flux, electric-charge; take away: multiplied by itself, the arrow by its components, the field through the surface, each electron's charge; equation: current
- **The electric field** (`electric-field`, electrostatics and circuits) — built from: pythagoras, charges, inverse-trig, vector, vector-sum; take away: the long side, Coulomb's field, the angle back, the arrow by its components, the vectors added head to tail
- **A dipole in a field** (`electric-dipole`, electrostatics and circuits) — built from: small-step, electric-field, vector, torque, cross-product, taylor; take away: the field's push, the arrow by its components, the arrow by its components, the turning, r × F; equation: dipole-torque
- **Electric potential and voltage** (`electric-potential`, electrostatics and circuits) — built from: small-step, electric-field, line-integral, potential-energy, potential, gradient; take away: the charge's field along its line, the field along the path, the field's push, the energy kept against the force
- **Gauss's law** (`gauss-law`, electrostatics and circuits) — built from: vector, electric-field, flux, accumulation, divergence-theorem, divergence; take away: the arrow by its components, the charge's field, the field through the surface, the area added up
- **Conductors: the charge goes to the outside** (`conductors`, electrostatics and circuits) — built from: small-step, power, gauss-law, electric-potential, divergence-theorem, laplacian; take away: multiplied by itself, Gauss's law
- **Capacitance** (`capacitance`, electrostatics and circuits) — built from: power, gauss-law, electric-potential, ratio, multiple-integral; take away: multiplied by itself, Gauss's law, the field across the gap; equation: capacitance
- **Dielectrics: a capacitor filled** (`dielectrics`, electrostatics and circuits) — built from: ratio, electric-dipole, gauss-law, electric-potential, capacitance; take away: the one over the other, the dipole's moment, the capacitor's voltage, Gauss's law, the field across the gap; equation: dielectric-constant
- **Electric power: a wire warms** (`electric-power`, electrostatics and circuits) — built from: small-step, multiplication, ohm, power, mechanical-power; take away: Ohm's law, multiplied by itself, the product; equation: electric-power
- **A battery: its EMF and inner resistance** (`emf`, electrostatics and circuits) — built from: linear-equation, ohm; take away: a·x + b = c, undone, Ohm's law; equation: terminal-voltage
- **Potential found from Laplace's equation** (`laplace-potential`, electrostatics and circuits) — built from: small-step, conductors, laplace-equation, separation; take away: one potential all over it, the pull to the neighbours' mean
- **A capacitor filling** (`rc-circuit`, electrostatics and circuits) — built from: small-step, capacitance, ohm, first-order-linear, growth; take away: the battery, the capacitor's voltage, Ohm's law; equation: rc-charging
- **The energy a capacitor keeps** (`capacitor-energy`, electrostatics and circuits) — built from: small-step, rc-circuit, capacitance, ohm, power, accumulation; take away: the capacitor filling, the capacitor's voltage, Ohm's law, multiplied by itself, the area added up; equation: capacitor-energy
- **Kirchhoff's rules: a network solved** (`kirchhoff`, electrostatics and circuits) — built from: small-step, ohm, linear-system, series-wires, elimination, inverse-matrix, parallel-wires, emf; take away: Ohm's law
- **Ohm's law: electrons knocked about** (`ohm`, electrostatics and circuits) — built from: random-walk, roots, electric-potential, electric-current, ratio, line; take away: collisions; equation: resistance
- **Two wires side by side** (`parallel-wires`, electrostatics and circuits) — built from: ohm, fractions; take away: collisions in both; equation: parallel-resistors
- **Two wires end to end** (`series-wires`, electrostatics and circuits) — built from: addition, ohm; take away: the join's charge moving the voltages; equation: ohms-law
- **Two charges push apart** (`charges`, electrostatics and circuits) — built from: small-step, electric-charge, sine, power, weight, vector, vector-sum, dot-product, newton-second; take away: each electron's charge, the sine, multiplied by itself, charge, the right ball's weight, the arrow by its components, the vectors added head to tail, the components' products added, the force over the mass; equation: coulomb
- **A charge between two plates** (`plates`, electrostatics and circuits) — built from: small-step, electric-potential, line; take away: the field; equation: potential-energy
- **The magnetic force on a moving charge** (`magnetic-force`, magnetism) — built from: vector, cross-product, electric-field; take away: the arrow by its components, the cross product, the field's push; equation: lorentz-force
- **The force on a current** (`force-on-wire`, magnetism) — built from: small-step, electric-current, vector, magnetic-force, accumulation, newton-second, line-integral; take away: the charge a second, the arrow by its components, the magnetic force, the area added up, the force over the mass; equation: force-on-wire
- **A charge circles in a magnetic field** (`magnetic-circle`, magnetism) — built from: small-step, vector, magnetic-force, cross-product, dot-product, inverse-trig, pythagoras, circle, centripetal-force; take away: the arrow by its components, the magnetic force; equation: cyclotron-radius
- **Ions sorted by mass** (`mass-spectrometer`, magnetism) — built from: magnetic-circle, ratio, roots; take away: the magnetic field; equation: cyclotron-radius
- **A loop turned: the motor** (`motor`, magnetism) — built from: small-step, vector, force-on-wire, sine, torque, cross-product, order; take away: the arrow by its components, the force on the current, the sine, the turning, r × F, its size; equation: magnetic-torque
- **The field of a current: Biot–Savart** (`biot-savart`, magnetism) — built from: pythagoras, cross-product, power, line-integral, accumulation, improper, vector, force-on-wire; take away: the long side, the cross product, multiplied by itself, the field along the path, the area added up, the arrow by its components, the force on the current; equation: wire-field
- **Ampère's law** (`ampere-law`, magnetism) — built from: vector, pythagoras, biot-savart, cross-product, line-integral, accumulation, stokes, curl; take away: the arrow by its components, the long side, an endless wire's field, the cross product, the field along the path, the area added up
- **Two currents pull together** (`parallel-currents`, magnetism) — built from: small-step, biot-savart, vector, force-on-wire, cross-product; take away: an endless wire's field, the arrow by its components, the force on the current
- **Displacement current** (`displacement-current`, magnetism) — built from: small-step, capacitance, ohm, gauss-law, vector, flux, ampere-law; take away: the capacitor's voltage, Ohm's law, Gauss's law, the arrow by its components, the field through the surface
- **The solenoid** (`solenoid`, magnetism) — built from: small-step, biot-savart, accumulation, ampere-law, line-integral; take away: a ring's field on its axis, the area added up; equation: solenoid-field
- **Faraday's law: a changing flux drives a current** (`faraday`, magnetism) — built from: sine, solenoid, vector, flux, stokes; take away: the sine, the coil's field inside, the arrow by its components, the field through the surface
- **Magnetic materials** (`magnetic-materials`, magnetism) — built from: solenoid, exponential-function, coin, expectation, large-numbers, vector-sum, motor; take away: the coil's field inside, e to the x, a throw, the mean, the mean so far
- **A generator: a coil turned in a field** (`generator`, magnetism) — built from: sine, trig-derivatives, faraday, motor; take away: the sine, the cosine's slope; equation: generator-emf
- **Inductance: the RL circuit** (`inductance`, magnetism) — built from: small-step, ohm, faraday, first-order-linear, growth; take away: Ohm's law; equation: rl-current
- **A magnet falls through a coil** (`induction`, magnetism) — built from: small-step, power, faraday, ohm, dot-product; take away: gravity speeding it
- **Maxwell's equations** (`maxwell`, magnetism) — built from: small-step, order, sine, curl, divergence, gauss-law, faraday, stokes, divergence-theorem, displacement-current; take away: its size, the sine, the field turning round, the field spreading out
- **Light: a wave of electric and magnetic fields** (`em-wave`, magnetism) — built from: small-step, roots, power, cosine-tangent, curl, maxwell, wave-equation, laplacian, wave-motion; take away: the field turning round, E's curl turns B, pulled by its neighbours, below its neighbours' mean, the cosine; equation: em-wave
- **An LC circuit rings** (`lc-circuit`, magnetism) — built from: small-step, capacitance, inductance, power, simple-harmonic, oscillator, characteristic; take away: the capacitor's voltage, the coil's answer, multiplied by itself, the swing's rate, √(k/m); equation: lc-frequency
- **The transformer** (`transformer`, magnetism) — built from: small-step, sine, inductance, ratio; take away: the sine, the coil's answer, the one over the other; equation: transformer
- **Alternating current: impedance and resonance** (`ac-circuits`, magnetism) — built from: small-step, euler-formula, ohm, capacitance, inductance, complex-product, roots, lc-circuit, resonance, rc-circuit, damped-driven; take away: e to the iθ, Ohm's law, the capacitor's voltage, the coil's answer, the square root, the product; equation: impedance
- **Light carries energy and pushes** (`poynting`, magnetism) — built from: small-step, em-wave, sine, vector, cross-product, wave-energy, expectation; take away: the sine, the arrow by its components, the cross product, the power carried, ½·k·A²·v; equation: poynting
- **Huygens' principle: every point a source** (`huygens`, optics) — built from: sine, interference, superposition, vector-sum, power, em-wave; take away: the speed of light, the sine, the turns apart, 2π·Δr/λ, the other wavelets, the arrows added, the vectors added head to tail, multiplied by itself
- **Light through two slits** (`double-slit`, optics) — built from: pythagoras, huygens, superposition, power, identities; take away: second slit, the long side, a point's wavelet, the arrows added, multiplied by itself, the half angle's cosine squared, twice; equation: double-slit
- **Light through one slit** (`single-slit`, optics) — built from: vector-sum, huygens, sine, vector, power, accumulation, fourier-transform; take away: waves from all across the slit
- **Light off a thin film** (`thin-film`, optics) — built from: superposition, interference, refraction, identities; take away: the half turn at the top
- **Light through turned filters** (`polariser`, optics) — built from: coin, projection, cosine-tangent, sine, pythagoras, power, em-wave; take away: the middle filter
- **Reflection: the angle returned** (`reflection`, optics) — built from: vector, dot-product, cross-product, order, inverse-trig, linear-map, em-wave; take away: the arrow by its components, turned back, not stopped, turned, stretched and sheared, the cross product, the components' products added, its size, the angle back; equation: law-of-reflection
- **Light takes the quickest way** (`refraction`, optics) — built from: small-step, em-wave, sine, inverse-trig, pythagoras, extrema; take away: the search for the least time; equation: snell
- **A lens makes an image** (`thin-lens`, optics) — built from: refraction, rational-function, linearization, pythagoras, roots; take away: bending at the glass; equation: thin-lens
- **Light kept inside a fibre** (`fibre`, optics) — built from: refraction, inverse-trig; take away: the cladding's lower index, the least-time path; equation: critical-angle
- **A curved mirror makes an image** (`mirror`, optics) — built from: vector-sum, reflection, pythagoras, rational-function, conics; take away: the mirror's curve, the normal's part taken away twice
- **A prism splits the colours** (`prism`, optics) — built from: power, dispersion, sine, refraction, roots, inverse-trig; take away: multiplied by itself, the sine, bent by Snell's law, multiplied by itself, the square root, the angle back
- **The diffraction grating** (`grating`, optics) — built from: sine, double-slit, roots-of-unity, power, geometric-series, sums; take away: the sine, two slits' waves added, turned k times, the terms added, the slits past two, multiplied by itself; equation: grating
- **Lenses together: eye, microscope, telescope** (`optical-instruments`, optics) — built from: thin-lens, linear-map, matrix-product; take away: a thin lens's power, one map after another
- **How fine a lens can see** (`resolution`, optics) — built from: thin-lens, single-slit, sine, cosine-tangent, accumulation, power, change-coordinates, fourier-transform; take away: the opening's half turn, the sine, the cosine, the area added up, multiplied by itself; equation: rayleigh-criterion
- **Light's speed is the same for everyone** (`light-postulate`, relativity) — built from: small-step, em-wave, relative-motion, ratio; take away: light's speed, the lamp's whatever, light, a wave of the fields, the velocity over the ground
- **Moving clocks run slow** (`time-dilation`, relativity) — built from: small-step, light-postulate, pythagoras, roots; take away: the other side's square, the square root; equation: time-dilation
- **Moving rods are shorter** (`length-contraction`, relativity) — built from: small-step, time-dilation; take away: a moving clock's rate; equation: length-contraction
- **The Lorentz transformation** (`lorentz`, relativity) — built from: small-step, length-contraction, matrix, linear-map, determinant; take away: a moving length, shorter, the matrix acting, how it scales an area; equation: lorentz-transformation
- **At the same time is not the same for all** (`simultaneity`, relativity) — built from: small-step, lorentz, linear-map, matrix; take away: the ship's motion, the event's time, the moving frame's
- **Speeds add, but never past light's** (`velocity-addition`, relativity) — built from: small-step, rational-function, time-dilation, limit, lorentz; take away: top over bottom, a moving clock's rate, the event's place, the moving frame's; equation: relativistic-velocity-addition
- **Spacetime and the interval** (`spacetime-interval`, relativity) — built from: sine, lorentz, dot-product, conics, spectral; take away: the sine, the event's place, the moving frame's, the components' products added
- **Momentum and energy at speed** (`relativistic-momentum`, relativity) — built from: small-step, power, roots, momentum, lorentz, kinetic-energy, taylor; take away: multiplied by itself, the square root, the mass times the velocity, the event's time, the moving frame's, the energy of motion; equation: relativistic-momentum
- **Mass is energy: E = mc²** (`mass-energy`, relativity) — built from: small-step, time-dilation, power, relativistic-momentum, multiplication; take away: a moving clock's rate, the energy its momentum carries; equation: mass-energy
- **Light's colour from a moving source** (`relativistic-doppler`, relativity) — built from: lorentz, doppler, ratio; take away: the event's time, the moving frame's, the wavelength stretched, λ·(1 + β), the one over the other; equation: relativistic-doppler
- **A glowing body: Planck's quanta** (`blackbody`, quantum) — built from: power, em-wave, boltzmann-factor, geometric-series, extrema, improper, thermal-radiation, power-series; take away: energy in quanta; equation: planck
- **Light frees electrons** (`photoelectric`, quantum) — built from: poisson, power, blackbody, line; take away: photons at random times; equation: photoelectric
- **Photons carry momentum: Compton's shift** (`compton`, quantum) — built from: photoelectric, cosine-tangent, mass-energy, vector, momentum-conservation, dot-product, roots; take away: a photon's energy, hc/λ, the cosine, the arrow by its components, the momentum that is left, the components' products added, the square root; equation: compton
- **Matter is a wave too: de Broglie** (`de-broglie`, quantum) — built from: roots, ratio, compton, interference; take away: the square root, the one over the other, the turns apart, 2π·Δr/λ; equation: de-broglie
- **The uncertainty principle** (`uncertainty`, quantum) — built from: de-broglie, power, roots, gaussian, covariance, fourier-transform; take away: a wave of matter's momentum, h/λ, multiplied by itself, the square root; equation: uncertainty
- **The wavefunction: chance as a wave** (`wavefunction`, quantum) — built from: de-broglie, power, cosine-tangent, density, complex, multiple-integral; take away: a wave of matter's momentum, h/λ, multiplied by itself, the cosine, ∫ψ₁ψ₂ over the left half; equation: born-rule
- **The Schrödinger equation** (`schrodinger`, quantum) — built from: small-step, roots, power, exponential-function, cosine-tangent, sine, wavefunction, energy-conservation, partial-derivative, separation; take away: the square root, the chances add to one, multiplied by itself, e to the x, the cosine, the sine, the i: each part turns the other; equation: schrodinger
- **A wave of matter in a box** (`matter-wave`, quantum) — built from: small-step, schrodinger, fourier, separation; take away: the search for each level; equation: particle-in-box
- **The quantum oscillator** (`quantum-oscillator`, quantum) — built from: matter-wave, roots, gaussian, polynomials, simple-harmonic; take away: the wave's search for each level, a spring's pull, ½mω²x²
- **A shallow well: the wave leaks out** (`finite-well`, quantum) — built from: matter-wave, roots, cosine-tangent, sine, exponential-function, newton-method; take away: the square root, the sine, the cosine, the box's lowest level, the root, by Newton's steps
- **Tunnelling through a barrier** (`tunnelling`, quantum) — built from: small-step, roots, order, power, exponential-function, cosine-tangent, sine, wavefunction, finite-well; take away: the square root, its size, multiplied by itself, e to the x, the cosine, the sine, the i: each part turns the other; equation: tunnelling
- **Observables as operators: expected values** (`operators`, quantum) — built from: de-broglie, power, roots, cosine-tangent, sine, expectation, schrodinger, spectral, orthogonal-functions; take away: a wave of matter's momentum, h/λ, multiplied by itself, the square root, the cosine, the sine; equation: expectation-value
- **Superposition and measurement** (`measurement`, quantum) — built from: complex, roots, projection, coin, operators; take away: its size squared, the square root, the shadow on the line, a throw, the state is now the level found
- **Angular momentum in quanta** (`quantum-angular-momentum`, quantum) — built from: roots, inverse-trig, pythagoras, operators, cosine-tangent, sine, eigen, legendre, power-series, orthogonal-functions, angular-momentum, spherical-harmonics; take away: the square root, the other side, the angle back; equation: angular-momentum-quantization
- **Spin: two states** (`spin`, quantum) — built from: cosine-tangent, coin, power, expectation, matrix, complex-eigen, two-state, quantum-angular-momentum; take away: the cosine, a throw, multiplied by itself, the next state, spin's quanta, ±ħ/2, the mean; equation: spin
- **The nucleus: its size and binding energy** (`binding-energy`, atoms and nuclei) — built from: mass-energy, roots, power; take away: the mass missing is energy, radius as the cube root of A; equation: binding-energy
- **Fission and fusion** (`fission-fusion`, atoms and nuclei) — built from: binding-energy, ratio; take away: the binding energies
- **Radioactive decay, nucleus by nucleus** (`radioactive-decay`, atoms and nuclei) — built from: exponential, growth, poisson, binding-energy, alpha-decay; take away: no memory; equation: radioactive-decay
- **A thing's age from what is left** (`dating`, atoms and nuclei) — built from: radioactive-decay, logarithm, beta-decay; equation: radioactive-decay
- **A nucleus whose daughter decays too** (`decay-chain`, atoms and nuclei) — built from: radioactive-decay, exponential, linear-ode-systems, alpha-decay, beta-decay
- **A charge flung past a nucleus** (`rutherford`, atoms and nuclei) — built from: small-step, charges, roots, polar, inverse-trig, angular-momentum, momentum-conservation, conics; take away: the nucleus's charge; equation: coulomb
- **Bohr's atom** (`bohr`, atoms and nuclei) — built from: de-broglie, fractions, power, centripetal-force, charges, roots, pythagoras; take away: a body's wavelength, h/p, multiplied by itself, the pull that bends the path round, Coulomb's push; equation: bohr-energy
- **Line spectra** (`spectra`, atoms and nuclei) — built from: bohr, power, fractions, grating; take away: the orbit's energy, Bohr's, multiplied by itself, parts taken, the first bright line's sine; equation: rydberg
- **Stimulated emission: the laser** (`laser`, atoms and nuclei) — built from: small-step, mass-action, spectra, boltzmann-factor; take away: each photon makes its twin, a photon's energy, the levels' gap
- **The hydrogen atom from Schrödinger's equation** (`hydrogen-atom`, atoms and nuclei) — built from: matter-wave, quantum-angular-momentum, roots, bohr, schrodinger, laguerre, spherical-harmonics, power, exponential-function; take away: the wave's search for each level, the turning's pull, l(l + 1)ħ²/2mr²; equation: hydrogen-energy
- **Alpha and beta decay** (`decay-kinds`, atoms and nuclei) — built from: binding-energy, tunnelling, alpha-decay, beta-decay, mass-energy; take away: the binding energies, the alpha tunnels through the wall; equation: alpha-decay
- **Alpha decay: the half-life from tunnelling** (`alpha-decay`, atoms and nuclei) — built from: binding-energy, charges, potential-energy, accumulation, finite-well, tunnelling, kinetic-energy, log-function, centre-of-mass; equation: half-life
- **Beta decay: the half-life from Fermi's rule** (`beta-decay`, atoms and nuclei) — built from: mass-energy, roots, charges, exponential-function, accumulation, log-function, power; take away: the daughter's charge on the lepton; equation: beta-spectrum
- **The exclusion principle: shells fill** (`exclusion`, atoms and nuclei) — built from: sums, power, spin, counting, hydrogen-atom; take away: the l a shell has, the terms added, two spins to an orbital, multiplied by itself, the terms added

### chemistry (59)
- **Collisions over a barrier** (`arrhenius`, chemistry) — built from: gas-speeds, temperature; take away: the barrier; equation: arrhenius
- **A first-order reaction** (`first-order`, chemistry) — built from: radioactive-decay, log-function, regression-line; take away: no memory; equation: first-order-rate
- **A second-order reaction: pairs must meet** (`second-order`, chemistry) — built from: meetings, boltzmann-factor, mass-action; equation: arrhenius
- **An equilibrium: Q comes to K** (`equilibrium`, chemistry) — built from: meetings, boltzmann-factor, mass-action; take away: the backward step; equation: reaction-quotient
- **Which way a reaction runs** (`free-energy`, chemistry) — built from: equilibrium, log-function, helmholtz; take away: the mixture's entropy, the backward step; equation: free-energy-quotient
- **Warmth moves an equilibrium** (`warmth-shift`, chemistry) — built from: equilibrium, arrhenius, boltzmann-factor; take away: the reaction's heat; equation: arrhenius
- **A catalyst: sooner, not further** (`catalyst`, chemistry) — built from: equilibrium, boltzmann-factor, quadratic; take away: the catalyst; equation: arrhenius
- **A cell's voltage, balanced** (`galvanic-cell`, chemistry) — built from: free-energy, boltzmann-factor, roots; take away: the potentiometer, the voltage's work in each step's free energy, the reaction; equation: nernst-cell
- **A concentration cell: E and ΔG** (`concentration-cell`, chemistry) — built from: nernst, free-energy; equation: nernst-cell
- **Metal plated by a current** (`plating`, chemistry) — built from: ohm, electric-current, electrolysis; take away: the circuit closed
- **Electrolysis: the metal a charge plates** (`electrolysis`, chemistry) — built from: ohm, emf, electric-current; take away: the circuit closed; equation: electrolysis-charge
- **A buffer: a weak acid and added base** (`buffer`, chemistry) — built from: mass-action, power, logarithm; equation: henderson-hasselbalch
- **An acid met by a base, drop by drop** (`titration`, chemistry) — built from: mass-action, logarithm; equation: ph
- **Water's own ions: Kw** (`water-ionization`, chemistry) — built from: equilibrium, logarithm; equation: water-ion-product
- **A salt dissolves until it can't** (`solubility`, chemistry) — built from: mass-action; take away: ions falling back onto the solid; equation: solubility-product
- **Light through a solution** (`beer-lambert`, chemistry) — built from: exponential, log-function, logarithm; take away: independent absorbers; equation: beer-lambert-law
- **Osmotic pressure: a membrane one kind cannot pass** (`osmosis`, chemistry) — built from: pressure; take away: the membrane; equation: osmotic-pressure
- **Two gases leak through a pinhole** (`effusion`, chemistry) — built from: gas-speeds; equation: graham
- **Vapour above a solution** (`vapour`, chemistry) — built from: two-state, pressure; take away: the dissolved thing at the surface, the vapour's return to the liquid; equation: raoult
- **Molecules race through a gel** (`gel`, chemistry) — built from: diffusion, electric-potential, viscosity; take away: the field; equation: stokes-drag
- **Spots climb a plate** (`chromatography`, chemistry) — built from: two-state; take away: the plate holding them
- **A vapour richer than its liquid** (`distillation`, chemistry) — built from: vapour; take away: A leaving more readily; equation: raoult
- **A solute shared between two liquids** (`extraction`, chemistry) — built from: two-state, boltzmann-factor, roots; take away: the layers pulling differently, the molecules crossing; equation: partition-coefficient
- **One ion, one channel: the Nernst potential** (`nernst`, chemistry) — built from: mass-action, boltzmann-factor, roots; take away: voltage pulls on ions; equation: nernst-membrane
- **Hydrogen's levels and its light** (`hydrogen`, chemistry) — built from: matter-wave, spectra; take away: the electron's wave; equation: rydberg
- **Where hydrogen's electron is found** (`orbital`, chemistry) — built from: hydrogen-atom, laguerre; take away: the electron's wave
- **Hydrogen's orbitals from their formulas** (`orbitals`, chemistry) — built from: orbital; take away: the search for the levels
- **Two protons share an electron** (`shared-electron`, chemistry) — built from: orbital, multiple-integral, simple-harmonic; take away: the protons' push on each other, the electron's shared wave
- **A bond vibrates** (`bond-vibration`, chemistry) — built from: oscillator, simple-harmonic, centre-of-mass; take away: the second atom free to move; equation: spring-period
- **A strand copied, base by base** (`copying`, chemistry) — built from: two-state, coin, boltzmann-factor; take away: the right base's better hold, a held base letting go
- **A weak acid ionizes in water** (`weak-acid`, chemistry) — built from: small-step, power, quadratic, logarithm; take away: recombination; equation: acid-ionization
- **A weak acid meets a strong base** (`weak-titration`, chemistry) — built from: weak-acid; take away: acid exchanging protons; equation: conjugate-hydrolysis
- **Limiting reactant and yield** (`limiting-reagent`, chemistry) — built from: mass-action, moles; take away: net reaction; equation: silicon-nitride-stoichiometry
- **A calorimeter measures a heat pulse** (`calorimetry`, chemistry) — built from: small-step, conduction, heat-capacity; take away: chamber–bath contact; equation: calorimeter-energy
- **Solute raises the boiling point** (`boiling-elevation`, chemistry) — built from: vapour, boltzmann-factor, phase-change, temperature; take away: solute lowering vapour pressure; equation: boiling-point-elevation
- **Solute lowers the freezing point** (`freezing-depression`, chemistry) — built from: vapour, boltzmann-factor, phase-change, temperature; take away: solute lowering the liquid; equation: freezing-point-depression
- **Electron domains spread out** (`electron-geometry`, chemistry) — built from: small-step, charges, dot-product, inverse-trig, pythagoras; take away: domain repulsion
- **SN1: departure before capture** (`sn1`, chemistry) — built from: first-order, mass-action; take away: leaving group departure, cation capture; equation: sn1-rate
- **SN2: two reactants, one step** (`sn2`, chemistry) — built from: meetings, mass-action; take away: encounters between partners; equation: sn2-rate
- **Le Châtelier's principle: a pushed equilibrium shifts back** (`le-chatelier`, chemistry) — built from: equilibrium, pressure; take away: the piston; equation: gas-molarity
- **A polar bond makes an infrared band** (`ir-band`, chemistry) — built from: bond-vibration, simple-harmonic, resonance, em-wave; take away: bond vibration, changing dipole; equation: ir-wavenumber
- **Hess’s law: two paths, one enthalpy change** (`hess-cycle`, chemistry) — built from: calorimetry, addition; take away: B-to-C heat measurement; equation: hess-formation
- **Which bond dipoles cancel?** (`molecular-polarity`, chemistry) — built from: electron-geometry, vector-sum, pythagoras, electric-dipole; take away: tetrahedral relaxation, adding all four dipoles; equation: bond-dipole
- **Neighbouring spins split an NMR line** (`nmr-multiplet`, chemistry) — built from: binomial, superposition, exponential-function, fourier-transform; take away: coupled spin ensemble
- **A conjugated chain takes ultraviolet and visible light** (`uv-vis`, chemistry) — built from: matter-wave, spectra, beer-lambert; equation: molar-absorptivity
- **Molecules hold each other** (`intermolecular-forces`, chemistry) — built from: charges, potential-energy, boltzmann-factor, simple-harmonic, spectra; take away: the Boltzmann factor; equation: keesom-energy
- **The energy that breaks a bond** (`bond-enthalpy`, chemistry) — built from: potential-energy, bond-vibration, spectra; equation: bond-energy
- **A molecule and its mirror image** (`chirality`, chemistry) — built from: cross-product, polariser; take away: telling the hands apart; equation: specific-rotation
- **Partial pressures: each gas pushes as if alone** (`partial-pressures`, chemistry) — built from: pressure; take away: the argon; equation: dalton-partial-pressure
- **Henry's law: a gas dissolves as its pressure** (`henry`, chemistry) — built from: pressure, two-state, boltzmann-factor; take away: the water; equation: henry
- **A molecule's mass spectrum: its isotopes sorted** (`mass-spec`, chemistry) — built from: electric-potential, magnetic-force; equation: cyclotron-radius
- **A real gas: van der Waals** (`real-gas`, chemistry) — built from: pressure, intermolecular-forces; take away: the pull between atoms, the atoms' own volume; equation: van-der-waals
- **Molecular orbitals: bonding and antibonding** (`molecular-orbitals`, chemistry) — built from: shared-electron, spin; take away: two spins to an orbital, the waves shared; equation: bond-order
- **Hybrid orbitals: sp, sp², sp³** (`hybridisation`, chemistry) — built from: electron-geometry, orbitals, multiple-integral, accumulation, dot-product; take away: the 2s mixed in, the domains' push
- **Periodic trends: ionization energy and size** (`periodic-trends`, chemistry) — built from: hydrogen-atom, exclusion, bohr, charges; take away: no two electrons alike
- **Hund's rule: the most parallel spins** (`hund`, chemistry) — built from: exclusion, spin; take away: no two electrons alike
- **Counting atoms by weighing them: the mole** (`moles`, chemistry) — built from: counting, ratio; take away: each atom weighed; equation: molar-mass
- **Two liquids mixing: the entropy of the ways** (`entropy-of-mixing`, chemistry) — built from: choosing, log-function, boltzmann-entropy; take away: neighbours trading places, the ways counted; equation: entropy-microstates
- **Electrons from copper to silver: oxidation and reduction** (`redox`, chemistry) — built from: charges, potential-energy, boltzmann-factor; take away: the charge pulling back

### biology (50)
- **Enzymes, turnover by turnover** (`enzyme`, biology) — built from: equilibrium; take away: the catalytic step; equation: michaelis-menten
- **A competitive inhibitor** (`inhibition`, biology) — built from: enzyme; equation: enzyme-inhibition
- **A drug taken again and again** (`drug-clearance`, biology) — built from: first-order; take away: clearance; equation: half-life
- **Enzymes put out of work** (`noncompetitive`, biology) — built from: enzyme; equation: michaelis-menten
- **A drug finds its receptors** (`dose-response`, biology) — built from: equilibrium; take away: letting go
- **A hormone holds its level** (`hormone`, biology) — built from: first-order; take away: the feedback, each molecule cleared on its own
- **A membrane finds its resting voltage** (`membrane-potential`, biology) — built from: nernst; take away: voltage pulls on ions, the Na⁺/K⁺ pump; equation: goldman
- **An action potential** (`action-potential`, biology) — built from: membrane-potential, small-step; take away: sodium channels, potassium channels, the ions' gradients; equation: hodgkin-huxley; link gate: exempt
- **A nerve impulse travels** (`axon`, biology) — built from: action-potential; take away: sodium channels along the axon; equation: hodgkin-huxley
- **Two pulses too close** (`refractory`, biology) — built from: action-potential; take away: sodium channels; equation: hodgkin-huxley
- **A muscle's twitches add up** (`muscle`, biology) — built from: action-potential, small-step
- **A synapse lets go in packets** (`quantal-release`, biology) — built from: binomial; take away: places letting go each on its own
- **Alleles in a population** (`hardy-weinberg`, biology) — built from: binomial; take away: random mating; equation: hardy-weinberg; link gate: exempt
- **Chance alone keeps or loses a form** (`drift`, biology) — built from: hardy-weinberg
- **Natural selection moves an allele** (`selection`, biology) — built from: hardy-weinberg; take away: selection against aa
- **Two forms kept by selection** (`balanced-selection`, biology) — built from: hardy-weinberg; take away: the loss of AA
- **Haemoglobin takes up oxygen** (`haemoglobin`, biology) — built from: mass-action; take away: the tense shape; equation: mwc
- **A neuron adds up its synapses** (`synapses`, biology) — built from: action-potential; take away: sodium channels
- **A cell in a bath swells or shrinks** (`cell-in-a-bath`, biology) — built from: osmosis; take away: the membrane holding the solute back
- **Why cells are small** (`cell-size`, biology) — built from: diffusion; take away: thermal kicks
- **A cell's surface falls behind its volume** (`surface-volume`, biology) — built from: fick; take away: the round shape, what crosses the membrane
- **One gene, crossed** (`one-gene-cross`, biology) — built from: binomial; take away: one copy enough for the look, each parent's copy drawn on its own
- **Two genes, crossed** (`dihybrid`, biology) — built from: binomial; take away: independent assortment; link gate: exempt
- **Two genes on one chromosome** (`linkage`, biology) — built from: poisson; take away: a second crossover undoing the first, crossovers falling by chance; link gate: exempt
- **Cells divide, with miscopies** (`cell-division`, biology) — built from: geometric, copying; take away: each cell divides in two; link gate: exempt
- **A strand copied, cycle after cycle** (`copying-cycles`, biology) — built from: geometric, coin; take away: copying; link gate: exempt
- **A trait carried on the X** (`x-linked`, biology) — built from: coin; take away: the father's plain X
- **A gene with three forms** (`three-forms`, biology) — built from: coin; take away: the hidden form each parent carries
- **A sensory neuron codes intensity in its rate** (`receptor`, biology) — built from: poisson, logarithm; take away: chance in when it fires, the logarithm
- **Breathing sets the blood's pH** (`breath-ph`, biology) — built from: small-step, lung; take away: breathing carrying carbon dioxide away; equation: henderson-hasselbalch
- **Insulin holds blood sugar steady** (`insulin`, biology) — built from: first-order, enzyme; take away: insulin speeding the uptake, the pancreas saturating, each gram absorbed on its own; link gate: exempt
- **An amino acid's charge** (`amino-acid`, biology) — built from: two-state; take away: the carboxyl group, the amino group; equation: henderson-hasselbalch; link gate: exempt
- **Amino acids find their pI** (`focusing`, biology) — built from: amino-acid; take away: the field
- **A protein folds and comes undone** (`folding`, biology) — built from: two-state; take away: the heat that holds it folded, chains hopping between the two; link gate: exempt
- **An enzyme in the warmth** (`enzyme-warmth`, biology) — built from: folding; take away: warmth undoing the fold; equation: arrhenius
- **The kidney gives glucose back** (`kidney`, biology) — built from: enzyme; take away: the carriers
- **The kidney filters the blood** (`filtration`, biology) — built from: pipe-flow; take away: the blood's proteins; equation: starling
- **A heart pumps into elastic arteries** (`circulation`, biology) — built from: pipe-flow, small-step; take away: elastic arteries
- **Oxygen crosses into the blood** (`lung`, biology) — built from: fick, haemoglobin; take away: haemoglobin, oxygen crossing the membrane
- **A breath drawn** (`breath`, biology) — built from: pipe-flow, small-step; take away: the lungs' spring back; equation: poiseuille
- **Two streams pass each other** (`countercurrent`, biology) — built from: small-step; take away: flowing opposite ways
- **Bacteria fill a plate** (`bacteria`, biology) — built from: logistic; take away: the food running short
- **Hunters and hunted** (`hunters-and-hunted`, biology) — built from: mass-action; take away: the hunting
- **One over the rate: inhibitors told apart** (`lineweaver-burk`, biology) — built from: inhibition, noncompetitive; take away: the competitive inhibitor, the enzymes put out of work; equation: enzyme-inhibition
- **A pathway held back by its end product** (`feedback-inhibition`, biology) — built from: inhibition, enzyme; take away: P binding the first enzyme; equation: enzyme-inhibition
- **A gene read: mRNA, then protein** (`gene-expression`, biology) — built from: first-order; take away: mRNA broken down
- **The lac operon: a repressor and its inducer** (`lac-operon`, biology) — built from: gene-expression, equilibrium, two-state; take away: the repressor sitting on the operator; link gate: exempt
- **Sites that help each other: the Hill plot** (`hill-plot`, biology) — built from: haemoglobin; equation: mwc
- **Two glands held by the second's hormone** (`endocrine-axis`, biology) — built from: first-order; take away: B's hold on the first gland, B cleared from the blood
- **Cells round the cycle: G1, S, G2, M** (`cell-cycle`, biology) — built from: first-order; take away: a cell leaving M as two

### psychology (24)
- **Hearing a faint tone** (`signal-detection`, psychology) — built from: gaussian; take away: noise in the response; link gate: exempt
- **Deciding: evidence gathered to a bound** (`decision`, psychology) — built from: random-walk
- **Choosing among many takes longer** (`hick`, psychology) — built from: decision; take away: halving the choices, weighing evidence for each halving
- **A test for a rare illness** (`screening`, psychology) — built from: signal-detection, coin; take away: the test reading the sign; link gate: exempt
- **Learning that a tone means food** (`learning`, psychology) — built from: small-step; take away: the food
- **Getting used to a sound** (`habituation`, psychology) — built from: learning, small-step; take away: fading between sounds
- **A lever and its schedule** (`operant`, psychology) — built from: learning; take away: the food, learning from the rewards
- **Seeing a colour with three cones** (`colour`, psychology) — built from: receptor; take away: the short and middle cones
- **Forgetting, and reviewing** (`forgetting`, psychology) — built from: exponential; take away: reviews, forgetting by chance
- **Telling two weights apart** (`weber`, psychology) — built from: gaussian; take away: noise that grows with the weight, noise summed from many small errors; link gate: exempt
- **How heavy it feels, in steps** (`fechner`, psychology) — built from: weber; take away: noise that grows with the weight
- **Blocking a second cue** (`blocking`, psychology) — built from: learning; take away: learned tone expectation; link gate: exempt
- **Serial search for a tilted bar** (`visual-search`, psychology) — built from: signal-detection; take away: item discrimination; link gate: exempt
- **A line judgment before a unanimous panel** (`conformity`, psychology) — built from: decision; take away: private evidence, public conformity; link gate: exempt
- **Free-running activity rhythm** (`circadian`, psychology) — built from: sine; take away: internal pacemaker; link gate: exempt
- **A tone in one of two intervals** (`paired-tone`, psychology) — built from: signal-detection; take away: compare sensory responses
- **Return to the conditioning chamber** (`renewal`, psychology) — built from: learning; take away: contextual associations; link gate: exempt
- **Stress drive through the HPA axis** (`stress-axis`, psychology) — built from: hormone; take away: endocrine secretion; link gate: exempt
- **Recency in recalling a list** (`recency`, psychology) — built from: exponential; take away: traces fading; link gate: exempt
- **Absolute threshold by constant stimuli** (`absolute-threshold`, psychology) — built from: signal-detection; take away: noisy listener
- **Recognising old items after a delay** (`recognition`, psychology) — built from: forgetting, signal-detection; take away: traces fading, noisy old-new judgement
- **Judging how common from what comes to mind** (`availability`, psychology) — built from: poisson, exponential; take away: cases heard by chance, traces fading; link gate: exempt
- **Sleep pressure and the daily clock** (`sleep-pressure`, psychology) — built from: sine, small-step; take away: circadian clock; link gate: exempt
- **Crammed and spread reviews before a test** (`spacing`, psychology) — built from: forgetting; take away: traces fading; link gate: exempt

### sociology (21)
- **An epidemic in a town** (`epidemic`, sociology) — built from: mass-action; take away: recovery; equation: sir
- **An epidemic among walkers** (`walking-town`, sociology) — built from: random-walk, mass-action; take away: walking
- **Herd immunity** (`herd-immunity`, sociology) — built from: epidemic; take away: immunity, the sickness passing at meetings
- **A crowd's guess** (`crowd`, sociology) — built from: gaussian; take away: independent guesses, each guess's own error; link gate: exempt
- **A jury of noisy listeners** (`jury`, sociology) — built from: signal-detection, binomial; take away: each juror deciding alone, each juror hearing the tone; link gate: exempt
- **A crowd tips** (`cascade`, sociology) — built from: gaussian; take away: watching the others, thresholds that differ; link gate: exempt
- **Neighbours copy neighbours** (`voters`, sociology) — built from: coin; take away: copying a neighbour
- **A town comes to agree** (`agreement`, sociology) — built from: small-step; take away: listening to neighbours
- **A town sorts itself** (`sorting`, sociology) — built from: coin; take away: moving when unhappy
- **News spreads round a ring** (`rumour`, sociology) — built from: coin; take away: shortcuts across the ring
- **An idea catches on** (`idea`, sociology) — built from: logistic; take away: taking it up from outside, word of mouth; link gate: exempt
- **A town's people, year by year** (`population`, sociology) — built from: exponential, geometric; take away: births, deaths; link gate: exempt
- **Fair exchanges, unequal ends** (`inequality`, sociology) — built from: coin; take away: the exchanges
- **Families rise and fall between classes** (`mobility`, sociology) — built from: coin, random-walk; take away: families moving between classes; link gate: exempt
- **Clinic coverage and case detection** (`screening-access`, sociology) — built from: screening; take away: clinic screening; link gate: exempt
- **Recall bias in matched interviews** (`recall-bias`, sociology) — built from: forgetting; take away: forgetting before interview; link gate: exempt
- **Age mix in two screening districts** (`age-standardization`, sociology) — built from: screening; take away: age-specific screening; link gate: exempt
- **Sharing medical claims in an insurance pool** (`claim-pool`, sociology) — built from: binomial; take away: independent member claims
- **Long episodes in a cross-sectional survey** (`length-bias`, sociology) — built from: exponential; take away: episode resolution; link gate: exempt
- **Occupied beds in a hospital ward** (`ward-beds`, sociology) — built from: poisson, exponential; take away: admissions by chance, discharges by chance; link gate: exempt
- **Friends of friends in a random town** (`friend-paradox`, sociology) — built from: binomial; take away: friend counts by chance

## Counts (from `universe-app --counts`)

Every report quotes these, printed from the code and by running the link gate:

```
lenses: 511
  mathematics: 175
  physics: 203
  chemistry: 38
  biology: 50
  psychology: 24
  sociology: 21
mathematics by branch:
  number and arithmetic: 14
  algebra: 14
  functions: 10
  trigonometry: 16
  calculus: 24
  series: 8
  vectors and matrices: 18
  differential equations: 11
  probability and statistics: 19
  statistics: 13
  networks: 4
  vector calculus: 12
  Fourier and PDEs: 12
physics by branch:
  kinematics: 10
  forces: 14
  energy and momentum: 16
  rotation: 9
  gravitation: 5
  oscillations: 8
  fluids: 12
  heat: 24
  waves and sound: 13
  electrostatics and circuits: 20
  magnetism: 21
  optics: 14
  relativity: 10
  quantum: 15
  atoms and nuclei: 12
link ends (built_from entries): 1919
  to numerical helpers (small-step, coin, mass-action), not counted: 205
  counted links: 1714
  links proven by a passing switch: 1665 (in lenses that pass the gate: 1662)
lenses that pass the gate: 468
  of them built only from helpers (nothing to prove): 20
lenses exempted (gate::UNPROVEN): 43
lenses with no switch: 15
lenses with a sourced equation: 254
```

## The link gate: what a lens must have to count

A link "built from" counts only when taking its part away breaks a law of the lens above. It is data on the
lens, and one test in two halves (`every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_{first,second}_half`
in `crates/universe/src/tests.rs`, logic in `crates/universe-core/src/gate.rs`; run each half alone) judges
every lens:

- Each switch is `Switch::part(name, part_key, rows)` when it takes away one of the parts in `built_from`,
  or `Switch::term(name, rows)` when it takes away a term of the lens's own model (every mathematics switch
  is a term). `rows` are names of `Model::observables` rows. `.after(seconds)` judges later than 20 s.
- With the switch on, each named row agrees with its law (within 5 %, or within two standard deviations of
  chance for a counted row with a spread). Off, the row still carries a prediction, misses it by more than
  that and by at least twice the on-state miss, and the measured value also misses the on-state run's
  prediction: the prediction may neither be dropped nor recomputed from the switch.
- A part whose ingredient lives in the part itself can be proven from inside instead: `Inside::new(part_key,
  part_switch_index, rows)` in `Lens.inside` takes that switch away inside the running lens, the gate
  itself in every instance of the part held (`Model::part_mut`), and the part's own rows must move and
  the lens's rows break by the same rule.
- Every part in `built_from` of a lens of any level must be removed by a passing switch or inside
  proof, except the numerical helpers in `gate::HELPERS` (small-step, coin, mass-action: the integrator,
  the coin and the chance-meeting engine); links to helpers are not counted.
- Every part a lens's model holds (not a helper, not a form's offered part) must be read: the gate takes
  each of the part's switches away inside the running lens (a part with none: each ingredient its own
  proofs take away inside it), in every instance held, again before every step, and some row must move
  (`gate::unread`); a part it has no hand on (`Model::part_mut`) is not shown read.
- A theorem's link is proven by the rows marked as its check (`Row::checks`), found by the mark and
  paired on both runs, never by name; a part of a form asked wrong is wrong only in the very form the
  lens runs (`Form::instance`), never in a second instance of it; `gate::instances_unread` lists a part's
  node in a form that no row reads.
- `gate::UNPROVEN` lists the lenses that do not pass yet, each with its faults. The test fails if a listed
  lens passes (take it off) or an unlisted one fails: the list can only shrink. `universe-app --gate` prints
  what fails now.

### Writer checklist (one scene, one batch)

1. One file, `crates/universe-<level>/src/<level>/<key with _>.rs`, and one line in that level's `LENSES` list in
   `<level>/mod.rs`, and `mod <file>; pub use <file>::*;` above it. Nothing else changes. Mathematics is
   one folder per branch of the spine (`math/<branch>/`, `spine::Branch::dir`): a lens of mathematics is a
   concept of `math::spine::SPINE` (same key), its file and line in its branch's `mod.rs`, and the rules
   first true at it in that branch's `RULES` (a test holds each branch's list to its own concepts).
   Physics is the same, one folder per branch of its spine (`phys/<branch>/`, `phys::spine::Branch::dir`):
   a lens of physics is a concept of `phys::spine::SPINE`, which names the mathematics and the physics it
   is built from, the units it reads and the sourced equations it is measured against
   (`phys::spine::table` lists what is written and which laws still need pinning). A physics lens is typed
   by value: its sliders `Slider`s (or `b.slider` on a form), its state quantities, every row a `Row`, its
   plot a `kit::Graph`.
   `cargo xtask new-lens <math|phys|chem|bio|psych|socio> <key> [topic]` writes all three: a lens that
   builds, runs, draws with the kit and has a passing law-test, ready to be turned into the real model.
   With `--solid` it also writes the scene in three dimensions: `crates/universe-core/src/solid/<file>.wgsl`
   (`map_`, `vol_`, `paint_`; a cut-away vessel whose liquid is as high as `D(0)`), its line in
   `universe::solid::SCENES`, `Model::solid` (the buffer from the model, a flat label, a place per part)
   and a test that the scene reads what the model holds.
2. The `Lens`: key, title, level, `topic` (kept as data, shown nowhere), scale, `built_from` (exactly the
   keys `Model::parts` returns, each part actually stepped), params, switches with their part and rows,
   `inside` proofs where needed, `binds` for parameters shared with a part, `formula` only when the pack has
   a pinned, sourced equation (else `None`), `poke`.
3. A law-test against an independent prediction (a closed form or another method, never the formula that
   drives the model); printed starting values in `universe::PRINTED`, else they are the student's settings.
4. No prose: labels of a few words, every number from the model, with its unit as a type (`.of::<Unit>()`;
   a unit not yet in `universe_physics::units` is added there once, with its dimension and size).
   Every letter of the sourced equation is named on the law card: a slider written with it (`Param::sym`)
   or a line in `universe::letters` (a name and a unit), checked by a test; every slider changes what is
   seen clearly from its least to its most (`universe::sliders`, `universe-app --sliders`).
5. The picture, by the concreteness spec of the look audit (`reports/look-audit.md`, "what the student must
   SEE"): the thing itself in its apparatus (a vessel, a membrane with its channels, an axon,
   a circuit with meters reading the model), not dots in a box; a lens that looks like another must be
   told apart by what its model does differently. Draw with the kit (`kit::depict`, `kit::look`): one
   style for every lens. Draw in 3D (`--solid`) where shape or arrangement is the point (sites, pockets,
   shells, membranes, channels); keep curves and plots flat. In 3D:
   - the shader draws only the buffer the model writes (`Solid::put`); nothing moves with time on its own;
   - colours from the palette only, `INK_*` (the same inks as `universe::ink`, with kind inks
     `POTASSIUM`, `SODIUM`, `SUBSTRATE`, `INHIBITOR`, `MEMBRANE_PROTEIN`, `LIPID`, `NEGATIVE`,
     `POSITIVE`); the materials are listed at the top of `crates/atlas-solid/src/shade.wgsl`;
   - labels on points with `Solid::label`, flat ones with `Solid::flat.tag`: the app places them so they
     never overlap, and drops one with no free place, so keep them few;
   - one `spots` entry per part (`None` for a part at work everywhere);
   - a test that reads the buffer back against the model; the app's test validates the joined shader;
   - look at it at 1280x800 and at 2560x1600 scale 2 (`--script 2560x1600 --scale 2`), from two angles
     (Q/E, R/F), and with V (flat).
   A running mean of a measured rate starts at its first measurement (`kit::Running`), never at zero.
6. Run, with your own `CARGO_TARGET_DIR`, `-j 3` at most:
   `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cargo xtask check --strict`,
   then `universe-app --gate` (your lens must not be listed) and the every-lens walkthrough:
   `sh crates/universe-app/tests/run-walkthrough.sh target/release/universe-app SHOTS all` (generated from
   the registry: every lens opened and shot, every lens made of others zoomed into once). Look at its shot.

### The writer's kit (`crates/universe-core/src/kit/`)

A lens is its model plus declarations; the kit carries the rest, in one look for every lens.

- **Defaults.** `Lens { key, title, level, topic, scale, built_from, formula, params, switches, poke, make,
  ..kit::LENS }`: what a lens does not have (inside proofs, binds, switches, a formula) it leaves out.
- **Sourced laws** (`phys::law`, with physics): the pack's equations as functions of quantities with their
  units, each with its pack key: `formula: Some(law::POISEUILLE.key)` and `law::poiseuille(r, l, dp, eta)`
  (each a `Q<Unit>`) for the row's prediction, in a `Row` of the law's unit.
  `law::LAWS` lists them and a universe-app test keeps every key in the pack. Use a law for what the model
  is measured against, never inside its step. A law not yet pinned is not added here: pin it with `xtask`
  first (until then the lens shows no equation).
- **The plot** (`kit::LawPlot`): `LawPlot::new(x_axis, y_axis).law(|x| ...).now([x, y], ink).done()`; also
  `.level(name, y)`, `.law_points(name, points)`, `.measured(name, trace, points, ink)`. The law's line spans
  the x axis by itself. `kit::Graph<X, Y>` is the same with quantities in and out (see "Units by value").
- **The pictures** (`kit::depict`, each a struct the lens fills from its model, then `.draw(stage)`):
  `Vessel` (beaker, cuvette, tank: glass, a liquid as strong as a concentration, particles, marks), `Beam`
  (light as bright as the share that gets through), `Membrane` (a bilayer of heads and tails, protein
  channels at given heights, sign pairs of the charge it holds), `Pipe` (bore, walls, tracers, each
  shell's speed and the law's profile), `Dish` (a Petri dish of rod-shaped cells, agar as rich as the food),
  `Cell` (membrane, cytoplasm, nucleus, particles inside), `Molecule` with `Element` (CPK inks, sizes by
  covalent radius, single to triple bonds), `Spring` (a helix between two points) and `SpringMass`,
  `FieldLines` (traced through the inverse-square field of charges at stage places; arrows only when asked,
  for a sign the model computes).
- **The look** (`kit::look`): `glass`, `liquid`, `wash` (a compartment), `ball` (a sphere lit from the upper
  left), `block`, `glow_path` (a curve that shines), `support` (a hatched fixed wall), `scatter` (`n` dots
  spread evenly; a count that changes moves no dot), `sign` (+ or −), and the stroke widths `pen::*`.
  Glow is kept for what carries energy or charge. `kit::note` and `kit::readout` put labels in one place.
- **A running mean** (`kit::Running`): `mean.add(x, dt, tau)`, then `mean.value`. It starts at the first
  measurement, not at zero, so a row is not red in the first seconds for want of time. (A mean written by
  hand as `v = v * k + x * (1 - k)` from `v = 0` reads low at the start: *A competitive inhibitor* read
  0.077 µM/s against 0.262 at 0.7 s for that reason; it uses `Running` now.)
- `universe-app --rows` lists every row with a law that is not green after 20 s from the start, judged by
  the gate or not; `--counts` and `--gate` judge the lenses on several threads.
- Every number, count, size, direction and sign a picture shows is handed to it by the lens from its model.
  Lenses on the kit so far: `oscillator`, `pipe-flow`, `charges`, `buoyancy`, `beer-lambert`, `nernst`
  (and the membrane-potential picture through it), `bacteria`, `kidney`, and `hanging-spring`, written with
  `new-lens`.

## What I would do next

0. Biology, psychology and sociology on the same standard as mathematics, physics and chemistry: typed
   sliders, rows and state (their crates still allow the untyped path), honest parts, and the census
   extended to them. Chemistry's own open ends are in the census (sliders that could carry their law's
   letter, fields held as plain numbers) and in the step 9.1 report.
1. Sliders on their cards: on a board the parameters are joined to the formulas by their letter (the slider
   shows the letter in the right column); a given number could be a small card of its own on the board,
   with its slider on it, wired to the formulas that read it.
2. The holder behind a part's window while it grows is drawn only when it is flat; a 3D holder could be
   drawn there too (its camera pulled back through the part's place).
3. Inequality's stake changes only how fast the town comes to its spread: a plot of the Gini index over
   time would show it (`sliders::UNCLEAR`).
4. The letters' names (`universe::letters`) are interface labels written with the lenses; where a pinned
   source defines a letter (its glossary), pinning that definition would let the card quote it instead.
5. Then the writers: new lenses bottom up, mathematics first, each passing the link gate, each slider clear.
6. Symbolic: derivations of coupled systems (the orbit, the wave) stop after their substitutions; a
   solver for linear systems (matrix exponentials, by the rules) would take them to closed forms. The
   e-graph's explanations wander through commutativity and associativity; a cost on proof length, or
   showing only the rules that change what is read, would make each zoom step one visible rewrite.
   A Morse lens (with a pinned source) would put the harmonic part and its measured range on screen.
