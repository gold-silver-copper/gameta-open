//! The wardrobe run with no window: by a script's commands, by a headless
//! loop whose game the test reaches into, and, where the machine has a GPU,
//! drawn for real and its pixels asked what LOOK.md promises of them.

use super::*;
use crate::render::{Place, Renderer, Style, small};
use crate::room::{BLOWS, CHOPS, PINS, ROWS_TILLED};
use crate::studio::{MOODS, NEAR, Tab, beside, close_pixels, hands_rect, texel_pixels};
use crate::folk::{Item, ItemKind, Slot, ToolKind, palette};
use gpu::Picture;
use std::time::Duration;
use window::{Config, Headless, Pixels, Script};

const FRAME: Duration = Duration::from_micros(16_667);

fn config() -> Config {
    Config::new("wardrobe")
}

fn pixels(size: [u32; 2]) -> Pixels {
    Pixels::new(size, 1.0).unwrap()
}

fn app(start: &Start) -> App {
    App::new(start).unwrap()
}

/// A scripted wardrobe that draws no pictures (so needs no GPU).
fn script(size: [u32; 2]) -> Script<App> {
    Script::new(
        &config(),
        || App::new(&Start::default()),
        pixels(size),
        false,
    )
    .unwrap()
}

/// Runs `line` and gives its answer, which must not be an error.
fn say(run: &mut Script<App>, line: &str) -> String {
    let answer = run.command(line, &|| false).unwrap().unwrap_or_default();
    assert!(!answer.starts_with("err"), "{line}: {answer}");
    answer
}

fn tool(kind: ToolKind) -> Item {
    ItemKind::Tool(kind).plain().unwrap()
}

/// A GPU, or None (said on stderr) where the machine has none.
fn device() -> Option<Gpu> {
    match Gpu::headless(&Options::default()) {
        Ok(gpu) => Some(gpu),
        Err(e) => {
            eprintln!("skipped: no GPU to test on here ({e})");
            None
        }
    }
}

#[test]
fn a_script_turns_the_figure_changes_the_light_and_walks_the_yard() {
    let mut run = script([1280, 720]);
    say(&mut run, "frames 2");
    let status = say(&mut run, "status");
    for word in [
        "mode=turntable",
        "tab=wardrobe",
        "view=whole",
        "who=Northern_Trapper",
        "dir=1",
        "pose=idle",
        "mood=Noon_Sun",
        "clipped=0",
    ] {
        assert!(status.contains(word), "{word} is not in: {status}");
    }
    for style in ["Manga", "Classic", "Anime"] {
        say(&mut run, "key tap KeyM");
        say(&mut run, &format!("wait style={style} 5"));
    }
    // Half a second of D turns the eye on round the figure.
    say(&mut run, "key down KeyD");
    say(&mut run, "frames 30");
    say(&mut run, "key up KeyD");
    assert_ne!(run.game().studio.dir(), crate::folk::ViewDir::new(1));
    say(&mut run, "key tap KeyW");
    say(&mut run, "wait pose=walk 5");
    say(&mut run, "key tap Space");
    say(&mut run, "wait pose=use 5");
    say(&mut run, "wait woodcutter's_axe_(ash_haft):_chop 60");
    say(&mut run, "key tap KeyL");
    say(&mut run, "wait mood=Golden_Dusk 5");
    say(&mut run, "key tap KeyL");
    say(&mut run, "wait mood=Torchlight_Crypt 5");
    // F looks closely at the head, and F again at the whole figure.
    say(&mut run, "key tap KeyF");
    say(&mut run, "wait view=close 5");
    assert!(say(&mut run, "status").contains("clipped=0"));
    say(&mut run, "key tap KeyF");
    say(&mut run, "wait view=whole 5");
    // Into the yard: the pointer is held, the mouse looks, W walks.
    say(&mut run, "key tap Tab");
    say(&mut run, "wait mode=fps 5");
    let before = run.game().studio.feet;
    assert_eq!(say(&mut run, "move 200 0"), "ok move");
    say(&mut run, "key down KeyW");
    say(&mut run, "frames 30");
    say(&mut run, "key up KeyW");
    let studio = &run.game().studio;
    assert!((studio.feet - before).length() > 1.0, "the walker walked");
    assert!(studio.look.yaw > 0.3, "the mouse turned the view");
    // F is the turntable's key: in the yard it is nobody's.
    say(&mut run, "key tap KeyF");
    say(&mut run, "frames 2");
    assert!(!run.game().studio.close);
    // Escape lets the pointer go and does not leave; Tab goes back.
    say(&mut run, "key tap Escape");
    say(&mut run, "frames 2");
    assert!(say(&mut run, "move 50 0").contains("ignored"));
    assert!(!run.exited());
    say(&mut run, "key tap Tab");
    say(&mut run, "wait mode=turntable 5");
    assert!(say(&mut run, "status").contains("clipped=0"));
}

/// The panel's widgets as they were last drawn: where, and what for.
fn widgets(h: &Headless<App>) -> Vec<(gpu::Rect, Action)> {
    h.game().ui.targets().map(|(r, a)| (r, *a)).collect()
}

/// A real click on the middle of the widget that asks for `action`.
fn click(h: &mut Headless<App>, action: Action) {
    let found = widgets(h).into_iter().find(|(_, a)| *a == action);
    let Some((rect, _)) = found else {
        panic!("no widget asks for {action:?}");
    };
    let at = [rect.x + rect.w / 2.0, rect.y + rect.h / 2.0];
    h.input(|i| i.moved_to(at, true));
    h.input(|i| i.press(Button::Mouse(MouseButton::Left)));
    h.frame(FRAME).unwrap();
    h.input(|i| i.release(Button::Mouse(MouseButton::Left)));
    h.frame(FRAME).unwrap();
}

/// Every widget is in its own part of the window (the panel or the
/// contact sheet), large enough to click, and over no other. How many
/// there are.
fn laid_out(h: &Headless<App>, size: [u32; 2], when: &str) -> usize {
    let what = format!("{size:?} {when}: {}", h.game().status());
    let wide = panel::width(Mode::Turntable, size);
    let small = h.game().ui.smaller(8.0).count();
    assert_eq!(small, 0, "{what}: a widget too small to click");
    let targets = widgets(h);
    for (k, (rect, action)) in targets.iter().enumerate() {
        let (left, right) = match action {
            Action::Inspect(_) => {
                assert!(h.game().studio.sheet);
                (wide, size[0] as f32)
            }
            _ => (0.0, wide),
        };
        assert!(
            rect.x >= left && rect.right() <= right + 0.5,
            "{what}: {action:?} is outside {left}..{right}"
        );
        assert!(
            rect.y >= 0.0 && rect.bottom() <= size[1] as f32 + 0.5,
            "{what}: {action:?} at {rect:?}"
        );
        for (other, theirs) in targets.iter().skip(k + 1) {
            let apart = rect.right() <= other.x + 0.01
                || other.right() <= rect.x + 0.01
                || rect.bottom() <= other.y + 0.01
                || other.bottom() <= rect.y + 0.01;
            assert!(apart, "{what}: {action:?} is over {theirs:?}");
        }
    }
    targets.len()
}

/// A stepper of the face: its name, what it asks for, and how many shapes
/// it goes round.
type Stepper = (&'static str, fn(i32) -> Action, usize);

/// The steppers of a face, in the panel's order.
const FACE: [Stepper; 12] = [
    ("skull", Action::Skull, crate::folk::Skull::ALL.len()),
    ("jaw", Action::Jaw, crate::folk::Jaw::ALL.len()),
    ("nose", Action::Nose, crate::folk::Nose::ALL.len()),
    ("brow", Action::Brow, crate::folk::Brow::ALL.len()),
    ("eyes", Action::Eyes, crate::folk::EyeShape::ALL.len()),
    ("eye colour", Action::EyeColor, crate::folk::EyeColor::ALL.len()),
    ("eye set", Action::EyeSet, crate::folk::EyeSpacing::ALL.len()),
    ("cheeks", Action::Cheeks, crate::folk::Cheeks::ALL.len()),
    ("mouth", Action::Mouth, crate::folk::Mouth::ALL.len()),
    ("ears", Action::Ears, crate::folk::Ears::ALL.len()),
    ("mark", Action::Mark, crate::folk::Mark::ALL.len()),
    ("eyewear", Action::Eyewear, crate::folk::Eyewear::ALL.len()),
];

/// The steppers of a body, in the panel's order.
const BODY: [fn(i32) -> Action; 10] = [
    Action::Height,
    Action::Build,
    Action::Shoulders,
    Action::Hips,
    Action::Posture,
    Action::Skin,
    Action::Hair,
    Action::HairColor,
    Action::Beard,
    Action::Age,
];

/// Every widget on the panel can be clicked, on each of its tabs and at
/// several window sizes, close on the head or not; none is under another
/// or off the window, and no text is ever cut, whatever a stepper shows.
#[test]
fn every_widget_is_clicked_and_every_text_fits() {
    for size in [
        [960, 540],
        [1280, 720],
        [1600, 900],
        [1920, 1080],
        [2560, 1440],
    ] {
        let mut h = Headless::at(&config(), app(&Start::default()), pixels(size), None).unwrap();
        h.frame(FRAME).unwrap();
        // What is drawn now is whole, in the panel, and its own.
        let fits = |h: &Headless<App>, when: &str| {
            let what = format!("{size:?} {when}: {}", h.game().status());
            assert_eq!(h.game().clipped(), 0, "{what}: a text is cut");
            laid_out(h, size, when)
        };
        for close in [false, true] {
            if close {
                click(&mut h, Action::CloseUp);
            }
            assert_eq!(h.game().studio.close, close);
            // The wardrobe: each slot in turn, so that every slot's kinds
            // and parts are drawn.
            click(&mut h, Action::Tab(Tab::Wardrobe));
            assert_eq!(h.game().studio.tab, Tab::Wardrobe);
            let mut most = 0;
            for round in 0..Slot::ALL.len() * 3 {
                let drawn = fits(&h, &format!("wardrobe round {round}"));
                // An empty slot has no parts or materials to click.
                assert!(drawn >= 24, "{size:?}: {drawn} widgets");
                most = most.max(drawn);
                let slot = Slot::ALL[round % Slot::ALL.len()];
                h.game_mut().studio.apply(Action::Slot(slot));
                h.game_mut().studio.apply(Action::Kind(1));
                h.game_mut().studio.apply(Action::Part(round % 3));
                h.frame(FRAME).unwrap();
            }
            assert!(most > 35, "{size:?}: {most} widgets at most");
            // The body and the face: every name a stepper of either can
            // show (nine colours of eye are the most there are of any).
            let face = FACE.map(|(_, step, _)| step);
            for (tab, least) in [(Tab::Body, 10 * 2), (Tab::Face, 12 * 2 + 1)] {
                click(&mut h, Action::Tab(tab));
                assert_eq!(h.game().studio.tab, tab);
                for round in 0..9 {
                    let drawn = fits(&h, &format!("{tab:?} round {round}"));
                    assert!(drawn > least + 8, "{size:?} {tab:?}: {drawn} widgets");
                    for step in BODY.into_iter().chain(face) {
                        h.game_mut().studio.apply(step(1));
                    }
                    h.frame(FRAME).unwrap();
                }
            }
            // A real click on a real widget, on each tab: the middle of
            // each in turn. (A tab's own button is clicked to get here.)
            for tab in Tab::ALL {
                click(&mut h, Action::Tab(tab));
                let mut clicked = 0;
                for (_, action) in widgets(&h) {
                    if matches!(action, Action::ToggleMode | Action::Tab(_)) {
                        continue;
                    }
                    // What was clicked before may have changed the list.
                    if !widgets(&h).iter().any(|(_, a)| *a == action) {
                        continue;
                    }
                    click(&mut h, action);
                    fits(&h, &format!("{tab:?} after {action:?}"));
                    // Inspecting a tile leaves the close-up. Return without
                    // selecting one here; the grid has its own click test.
                    if action == Action::Sheet {
                        click(&mut h, Action::Sheet);
                    }
                    clicked += 1;
                }
                assert!(clicked > 18, "{size:?} {tab:?}: {clicked} clicked");
                assert_eq!(h.game().studio.tab, tab);
            }
            // The close-up's own button was among them on each of the
            // three tabs: clicked three times it is the other way, and
            // once more as it was.
            assert_eq!(h.game().studio.close, !close);
            click(&mut h, Action::CloseUp);
            assert_eq!(h.game().studio.close, close);
        }
        assert_eq!(h.game().studio.mode, Mode::Turntable);
    }
}

/// A window too low for the panel's rows as they are in a high one has
/// everything that is clicked still: on all three tabs, with any slot's thing
/// and its materials shown, the widgets ask for what a high window's ask
/// for, each is laid out whole and large enough to click, and a real
/// click on each is taken.
#[test]
fn a_low_window_s_panel_keeps_everything_that_is_clicked() {
    let open = |size: [u32; 2]| {
        let mut h = Headless::at(&config(), app(&Start::default()), pixels(size), None).unwrap();
        h.frame(FRAME).unwrap();
        h
    };
    // What the widgets ask for, in an order of its own.
    let asked = |h: &Headless<App>| {
        let mut all: Vec<String> = widgets(h).iter().map(|(_, a)| format!("{a:?}")).collect();
        all.sort();
        all
    };
    for size in [
        [320u32, 200],
        [640, 240],
        [1280, 300],
        [500, 371],
        [960, 439],
    ] {
        let (mut low, mut high) = (open(size), open([1280, 720]));
        let mut both = |low: &mut Headless<App>, action: Action| {
            for h in [&mut *low, &mut high] {
                h.game_mut().studio.apply(action);
                h.frame(FRAME).unwrap();
            }
            asked(&high)
        };
        // The wardrobe: each slot empty, and with each of two kinds.
        for slot in Slot::ALL {
            both(&mut low, Action::Slot(slot));
            for _ in 0..3 {
                let wanted = both(&mut low, Action::Kind(1));
                laid_out(&low, size, &format!("{slot:?}"));
                assert_eq!(asked(&low), wanted, "{size:?} {slot:?}");
            }
        }
        // The body: ten steppers; the face: twelve and a button; and
        // with each what is on every tab.
        for (tab, own) in [(Tab::Body, 10 * 2), (Tab::Face, 12 * 2 + 1)] {
            let wanted = both(&mut low, Action::Tab(tab));
            assert!(laid_out(&low, size, tab.name()) > own + 8, "{size:?}");
            assert_eq!(asked(&low), wanted, "{size:?} {tab:?}");
        }
        // A real click on each, on each tab.
        for tab in Tab::ALL {
            click(&mut low, Action::Tab(tab));
            assert_eq!(low.game().studio.tab, tab);
            let was = low.game().studio.close;
            click(&mut low, Action::CloseUp);
            assert_eq!(low.game().studio.close, !was, "{size:?} {tab:?}");
            for (_, action) in widgets(&low) {
                if matches!(action, Action::ToggleMode | Action::Tab(_)) {
                    continue;
                }
                // What was clicked before may have changed the list.
                if !widgets(&low).iter().any(|(_, a)| *a == action) {
                    continue;
                }
                let told = |h: &Headless<App>| {
                    let studio = &h.game().studio;
                    (studio.who.face, studio.mood, studio.dir())
                };
                let before = told(&low);
                click(&mut low, action);
                laid_out(&low, size, &format!("{tab:?} after {action:?}"));
                if action == Action::Sheet {
                    click(&mut low, Action::Sheet);
                }
                // A stepper that goes round is another value at once.
                let round = matches!(
                    action,
                    Action::Skull(_)
                        | Action::Eyes(_)
                        | Action::EyeColor(_)
                        | Action::EyeSet(_)
                        | Action::Mark(_)
                        | Action::Eyewear(_)
                        | Action::Age(_)
                        | Action::Mood(_)
                        | Action::Turn(_)
                );
                if round {
                    assert_ne!(told(&low), before, "{action:?}");
                }
            }
        }
        // The last stepper of the face, the last of the body, and the
        // face's button.
        for (tab, last) in [
            (Tab::Face, Action::Mark(1)),
            (Tab::Body, Action::Age(-1)),
            (Tab::Face, Action::RandomFace),
        ] {
            let face = low.game().studio.who.face;
            click(&mut low, Action::Tab(tab));
            click(&mut low, last);
            assert_ne!(low.game().studio.who.face, face, "{size:?}: {last:?}");
        }
    }
}

/// The three tabs are three thirds of one panel: the body's has the
/// body's measures and posture, the skin, the hair, the beard and the
/// age, and nothing of the face or the wardrobe; the face's has the
/// face's twelve steppers and its button and nothing else's; the
/// wardrobe's has the slots, a hood's button, kinds, parts and materials
/// and nothing of the person. What is
/// over and under them is on all three.
#[test]
fn each_tab_shows_its_own_third_of_the_panel() {
    let mut h = Headless::at(&config(), app(&Start::default()), pixels([1280, 720]), None).unwrap();
    h.frame(FRAME).unwrap();
    let body = |a: &Action| BODY.iter().any(|step| [step(1), step(-1)].contains(a));
    let face = |a: &Action| {
        let stepped = |(_, step, _): &Stepper| [step(1), step(-1)].contains(a);
        *a == Action::RandomFace || FACE.iter().any(stepped)
    };
    let wardrobe = |a: &Action| {
        matches!(
            a,
            Action::Slot(_)
                | Action::Kind(_)
                | Action::Part(_)
                | Action::Material(_)
                | Action::Hood
        )
    };
    let count = |h: &Headless<App>, of: &dyn Fn(&Action) -> bool| {
        widgets(h).iter().filter(|(_, a)| of(a)).count()
    };
    let shared = |h: &Headless<App>| {
        let all = widgets(h).into_iter();
        let kept: Vec<_> = all
            .filter(|(_, a)| !body(a) && !face(a) && !wardrobe(a))
            .collect();
        kept
    };
    let actions = |all: &[(gpu::Rect, Action)]| all.iter().map(|(_, a)| *a).collect::<Vec<_>>();
    assert_eq!(h.game().studio.tab, Tab::Wardrobe, "as it opens");
    // Nine slots, a kind's two ends, and the parts and materials.
    assert!(count(&h, &wardrobe) > 9 + 2 + 3);
    assert_eq!((count(&h, &body), count(&h, &face)), (0, 0));
    let over_and_under = shared(&h);
    // Three tabs, and under every one the light, the view and the
    // close-up.
    let tabs = Tab::ALL.map(Action::Tab);
    assert!(
        tabs.iter()
            .all(|tab| actions(&over_and_under).contains(tab))
    );
    for under in [Action::Mood(1), Action::Turn(1), Action::CloseUp] {
        assert!(actions(&over_and_under).contains(&under), "{under:?}");
    }
    let row = |h: &Headless<App>, action: Action| {
        let found = widgets(h).into_iter().find(|(_, a)| *a == action);
        found.map(|(r, _)| (r.y, r.bottom()))
    };
    // Each stepper has two ends; the face has its button besides.
    for (tab, own, steppers) in [(Tab::Body, 10 * 2, 10), (Tab::Face, 12 * 2 + 1, 12)] {
        click(&mut h, Action::Tab(tab));
        assert_eq!(h.game().studio.tab, tab);
        let counts = (count(&h, &body), count(&h, &face), count(&h, &wardrobe));
        let wanted = match tab {
            Tab::Body => (own, 0, 0),
            _ => (0, own, 0),
        };
        assert_eq!(counts, wanted, "{tab:?}");
        // What is over the tabs and under them is as it was, in place.
        assert_eq!(actions(&shared(&h)), actions(&over_and_under), "{tab:?}");
        // The tabs are one row, right under Randomize, Walk and Use.
        let (buttons, first) = (
            row(&h, Action::Randomize).unwrap(),
            row(&h, Action::Tab(Tab::Body)).unwrap(),
        );
        for other in tabs {
            assert_eq!(row(&h, other), Some(first), "one row of tabs");
        }
        assert!(
            first.0 >= buttons.1 && first.0 - buttons.1 < 4.0,
            "{buttons:?} {first:?}"
        );
        // Its steppers are under the tabs, one under another, none on
        // another's row, and the light is under them all.
        let own: Vec<_> = widgets(&h)
            .into_iter()
            .filter(|(_, a)| body(a) || face(a))
            .collect();
        let rows: std::collections::BTreeSet<i64> =
            own.iter().map(|(r, _)| r.y.round() as i64).collect();
        let lines = steppers + usize::from(tab == Tab::Face);
        assert_eq!(rows.len(), lines, "{tab:?}: a stepper a row");
        let light = row(&h, Action::Mood(1)).unwrap();
        for (r, a) in &own {
            assert!(r.y >= first.1 && r.bottom() <= light.0, "{tab:?} {a:?}");
        }
        assert!(
            h.game()
                .status()
                .contains(&format!("tab={}", tab.name().to_lowercase()))
        );
        assert_eq!(h.game().clipped(), 0, "{tab:?}");
    }
    click(&mut h, Action::Tab(Tab::Wardrobe));
    assert!(h.game().status().contains("tab=wardrobe"));
    assert_eq!(actions(&shared(&h)), actions(&over_and_under));
    // Someone else, or anyone, is shown on the tab that was open.
    for tab in [Tab::Face, Tab::Body] {
        click(&mut h, Action::Tab(tab));
        click(&mut h, Action::Preset(1));
        click(&mut h, Action::Randomize);
        assert_eq!(h.game().studio.tab, tab);
    }
}

/// Each stepper of the face, clicked for real, goes round every shape of
/// its own part and of no other, and each shape is another picture on
/// the turntable; `Randomize face` gives another face to the same body in
/// the same things, the same faces for the same seed.
#[test]
fn the_face_s_steppers_and_its_button_change_the_face_and_nothing_else() {
    let open = || {
        let mut h =
            Headless::at(&config(), app(&Start::default()), pixels([1600, 900]), None).unwrap();
        h.frame(FRAME).unwrap();
        click(&mut h, Action::Tab(Tab::Face));
        h
    };
    let mut h = open();
    let sprite = |h: &Headless<App>| {
        let shot = h.game().studio.shot([1600, 900], 0.0);
        shot.scene().sprite.unwrap().surface.clone()
    };
    // The names the panel shows for the face, in the steppers' order.
    let named = |h: &Headless<App>| named_of(&h.game().studio.who);
    assert_eq!(
        named(&h).map(|(name, _)| name.to_lowercase()),
        FACE.map(|f| f.0.to_owned())
    );
    // The front corner, where a face is seen; and nothing over the face:
    // no hood, no collar, no hair and no beard.
    let studio = &mut h.game_mut().studio;
    studio.orbit = std::f32::consts::FRAC_PI_4;
    studio.who.wardrobe.clear(Slot::Head);
    studio.who.wardrobe.clear(Slot::Cloak);
    (studio.who.hair, studio.who.beard) = (crate::folk::HairStyle::Bald, crate::folk::BeardStyle::None);
    for (k, (part, step, shapes)) in FACE.into_iter().enumerate() {
        for by in [1, -1] {
            let before = h.game().studio.who.clone();
            let mut seen = vec![(named(&h)[k].1, sprite(&h))];
            for _ in 1..shapes {
                click(&mut h, step(by));
                let now = (named(&h)[k].1, sprite(&h));
                assert!(
                    seen.iter().all(|(name, s)| *name != now.0 && *s != now.1),
                    "{part} {by}: {} is seen twice",
                    now.0
                );
                seen.push(now);
                // Only that part of the face is another.
                let mut others = named(&h);
                others[k] = named_of(&before)[k];
                assert_eq!(others, named_of(&before), "{part} {by}");
            }
            click(&mut h, step(by));
            assert_eq!(
                h.game().studio.who,
                before,
                "{part} {by}: round to where it was"
            );
        }
    }
    // Another face, keeping Age (edited on Body) and the rest as it was.
    h.game_mut().studio.who.face.age = crate::folk::Age::Old;
    let mut faces = vec![h.game().studio.who.face];
    for _ in 0..12 {
        let before = h.game().studio.who.clone();
        click(&mut h, Action::RandomFace);
        let who = h.game().studio.who.clone();
        assert_eq!(who.face.age, crate::folk::Age::Old, "RandomFace preserves Age");
        faces.push(who.face);
        assert_eq!(
            crate::folk::Character {
                face: before.face,
                ..who
            },
            before
        );
        assert_eq!(h.game().clipped(), 0, "{:?}", h.game().studio.who.face);
    }
    let different: std::collections::HashSet<_> = faces.iter().collect();
    assert!(different.len() >= 12, "{} faces in 13", different.len());
    // The same clicks from the same seed are the same faces.
    let mut again = open();
    again.game_mut().studio.who.face.age = crate::folk::Age::Old;
    let theirs: Vec<_> = (0..12)
        .map(|_| {
            click(&mut again, Action::RandomFace);
            again.game().studio.who.face
        })
        .collect();
    assert_eq!(theirs[..], faces[1..]);
}

fn named_of(who: &crate::folk::Character) -> [(&'static str, &'static str); 12] {
    crate::studio::features(&who.face).map(|(name, shown, _)| (name, shown))
}

/// A close-up is the same figure, its head in the picture: the sprite
/// faces the eye squarely and its texels are square; the head and all
/// that is on it, as the sprite has them, are in what is seen of the
/// picture beside the panel, whoever it is, from every side, in a wide
/// window, a square one, a high one and one of a few pixels; and nothing
/// of the sprite is near the plane that cuts what is too near. Where a
/// texel has a pixel of room it is a whole number of them, as many as
/// the room across and down both allow, and its edges are the pixels'.
/// The button and F go there, and back to exactly where it was.
#[test]
fn a_close_up_frames_the_head_in_whole_texels() {
    let [tw, th] = crate::folk::SPRITE_SIZE.map(|v| v as f32);
    let sizes = [
        [1280u32, 720],
        [1600, 900],
        [1601, 901],
        [1920, 1080],
        [2560, 1440],
        [960, 540],
        [1000, 1000],
        [720, 1280],
        [320, 200],
        [16, 8],
        [16, 16],
        [3, 200],
        [2, 450],
        [200, 3],
        [1, 1],
    ];
    let mut studio = Studio::new(1);
    let presets = studio.preset_names().len();
    let mut whole_texels = 0;
    // Everyone there is a preset of, and then some who are anyone.
    for who in 0..presets + 24 {
        studio.apply(match who < presets {
            true => Action::Preset(1),
            false => Action::Randomize,
        });
        for turn in 0..8 {
            studio.apply(Action::Turn(1));
            let dir = studio.dir();
            // The head as the sprite has it, and the texel looked at.
            let [left, top, right, bottom] = studio
                .model()
                .head_bounds(&studio.who, dir)
                .unwrap()
                .map(|v| v as f32);
            let [hx, hy] = studio.model().head_middle(&studio.who, dir).map(f32::round);
            assert!(left < hx && hx < right && top < hy && hy < bottom);
            for (nth, size) in sizes.into_iter().enumerate() {
                let (_, [sw, sh]) = small(size);
                let panel = panel::width(Mode::Turntable, size);
                let (from, [open_wide, open_high]) = beside(size, panel);
                let what = format!("{size:?} {} {}", studio.who.name, dir.name());
                studio.apply(Action::CloseUp);
                assert!(studio.close);
                let shot = studio.shot(size, panel);
                let scene = shot.scene();
                let draw = scene.sprite.unwrap();
                let Place::World {
                    origin,
                    across,
                    upward,
                    ..
                } = draw.place
                else {
                    panic!("the figure stands in the world");
                };
                // A texel's corner in the sprite, as a place in the world.
                let corner = |x: f32, y: f32| origin + across * (x / tw) + upward * (1.0 - y / th);
                // A place in the small picture's pixels, from its top left.
                let pixel = |at: glam::Vec3| {
                    let clip = scene.view_proj.project_point3(at);
                    glam::Vec2::new(
                        (clip.x + 1.0) / 2.0 * sw as f32,
                        (1.0 - clip.y) / 2.0 * sh as f32,
                    )
                };
                // Nothing of the sprite is at the near plane or before it.
                for (x, y) in [(0.0, 0.0), (tw, 0.0), (0.0, th), (tw, th), (hx, hy)] {
                    let at = scene.view_proj * corner(x, y).extend(1.0);
                    let depth = at.z / at.w;
                    assert!(at.w > 4.0 * NEAR, "{what}: {} m off", at.w);
                    assert!(depth > 0.0 && depth < 1.0, "{what}: depth {depth}");
                }
                let wide = pixel(corner(tw, th)) - pixel(corner(0.0, th));
                let high = pixel(corner(0.0, th)) - pixel(corner(0.0, 0.0));
                assert!(wide.y.abs() < 0.01 && high.x.abs() < 0.01, "{what}: level");
                let (per_x, per_y) = (wide.x / tw, high.y / th);
                let k = close_pixels([open_wide, open_high], studio.model());
                // Every pixel of the small picture that is all in the
                // window and none of it under the panel is counted: the
                // panel's edge is a pixel's edge of the window.
                assert_eq!(panel, panel.round(), "{what}");
                let (scale, _) = small(size);
                let (shown, covered) = (size[0] / scale, (panel as u32).div_ceil(scale));
                let whole_open = shown.max(1).saturating_sub(covered);
                if whole_open > 0 {
                    assert_eq!(open_wide, whole_open, "{what}");
                    assert_eq!(from, covered.min(shown.max(1)), "{what}");
                } else {
                    assert_eq!(open_wide, 1, "{what}");
                    assert_eq!(from, (panel as u32 / scale).min(sw - 1), "{what}");
                }
                let near = |a: f32, b: f32| (a - b).abs() < 0.01;
                assert!(
                    near(per_x, k) && near(per_y, k),
                    "{what}: {per_x} by {per_y} pixels to a texel, not {k}"
                );
                // The head, and all that is on it, is in what is seen
                // beside the panel, even when only a partial column remains.
                let (first, last) = (pixel(corner(left, top)), pixel(corner(right, bottom)));
                let (seen_from, seen_to) = (from as f32, (from + open_wide) as f32);
                assert!(
                    first.x >= seen_from - 0.01 && last.x <= seen_to + 0.01,
                    "{what}: columns {} to {} of {seen_from} to {seen_to}",
                    first.x,
                    last.x
                );
                assert!(
                    first.y >= -0.01 && last.y <= open_high as f32 + 0.01,
                    "{what}: rows {} to {} of {open_high}",
                    first.y,
                    last.y
                );
                if k >= 1.0 {
                    // Whole pixels to a texel, and every texel's edges
                    // on the pixels' edges: the texel looked at is at
                    // the middle of what is seen, on a pixel's corner.
                    assert_eq!(k, k.round(), "{what}");
                    let middle = pixel(corner(hx, hy));
                    let wanted = ((from + open_wide / 2) as f32, (open_high / 2) as f32);
                    assert!(
                        near(middle.x, wanted.0) && near(middle.y, wanted.1),
                        "{what}: the head is at {middle}, not {wanted:?}"
                    );
                    for at in [first, last] {
                        assert!(
                            near(at.x, at.x.round()) && near(at.y, at.y.round()),
                            "{what}: {at} is on no pixel's corner"
                        );
                    }
                    whole_texels += 1;
                    // Where the room across is no less than the room
                    // down, the head is nearer than the whole figure.
                    if open_wide >= open_high {
                        assert!(k > texel_pixels(studio.zoom, sh) as f32, "{what}: nearer");
                    }
                }
                studio.apply(Action::CloseUp);
                // One window each time: the same sprite as the whole
                // figure's, and back to the whole figure as it was.
                if nth != (who + turn) % sizes.len() {
                    continue;
                }
                let back = studio.shot(size, panel);
                let whole = back.scene();
                assert_eq!(Some(draw.surface), whole.sprite.map(|s| s.surface));
                let Some(Place::World { origin, .. }) = whole.sprite.map(|s| s.place) else {
                    panic!("the figure stands in the world");
                };
                let at = whole.view_proj * origin.extend(1.0);
                assert!(
                    at.w > 4.0 * NEAR,
                    "{what}: the whole figure, {} m off",
                    at.w
                );
                studio.apply(Action::CloseUp);
                studio.apply(Action::CloseUp);
                let again = studio.shot(size, panel);
                assert_eq!(again.scene().view_proj, whole.view_proj, "{what}");
                assert_eq!(
                    again.scene().sprite.map(|s| s.place),
                    whole.sprite.map(|s| s.place)
                );
            }
        }
    }
    // Every window of a hundred pixels or more had whole pixels to a texel.
    assert_eq!(whole_texels, (presets + 24) * 8 * 9);
    // The wheel is the whole figure's: a close-up is as near as it is.
    let mut studio = Studio::new(1);
    studio.apply(Action::CloseUp);
    let before = studio.shot([1280, 720], 0.0).scene().view_proj;
    studio.tick(
        0.016,
        Walk {
            zoom: 1.0,
            ..Walk::default()
        },
    );
    assert_eq!(studio.shot([1280, 720], 0.0).scene().view_proj, before);
    // Whatever room there is has a close-up, down to none at all: never
    // fewer pixels to a texel where there is more room, never more than
    // the room across or the room down allows, and whole wherever a
    // texel has a pixel.
    for model in [crate::folk::raster::Model::Classic, crate::folk::raster::Model::Anime] {
        let fit = |open| close_pixels(open, model);
        let sides = [0u32, 1, 45, 46, 50, 96, 144, 300, 540, u32::MAX];
        for (k, wide) in sides.into_iter().enumerate() {
            for (j, high) in sides.into_iter().enumerate() {
                let pixels = fit([wide, high]);
                let what = format!("{wide} by {high}: {pixels}");
                assert!(pixels.is_finite() && pixels > 0.0, "{what}");
                assert!(pixels < 1.0 || pixels == pixels.round(), "{what}");
                for (room, reach) in [wide, high].into_iter().zip(model.head_reach()) {
                    let most = room.max(1) as f32 / (2 * reach) as f32;
                    assert!(pixels <= most * 1.001, "{what}: past the room");
                }
                for less in sides.iter().take(k) {
                    assert!(fit([*less, high]) <= pixels, "{what}");
                }
                for less in sides.iter().take(j) {
                    assert!(fit([wide, *less]) <= pixels, "{what}");
                }
            }
        }
        assert!(fit([300, 300]) > (300 / crate::folk::SPRITE_SIZE[1]) as f32);
    }
}

/// No step that can be asked for is past what a count holds: the
/// greatest and the least of every stepper are taken, and are what as
/// many single steps would have come to (the body's measures stop at
/// their ends; everything else goes round).
#[test]
fn the_greatest_and_the_least_step_of_every_stepper_is_taken() {
    let steppers: [fn(i32) -> Action; 26] = [
        Action::Preset,
        Action::Height,
        Action::Build,
        Action::Shoulders,
        Action::Hips,
        Action::Posture,
        Action::Skin,
        Action::Hair,
        Action::HairColor,
        Action::Beard,
        Action::Age,
        Action::Skull,
        Action::Jaw,
        Action::Nose,
        Action::Brow,
        Action::Eyes,
        Action::EyeColor,
        Action::EyeSet,
        Action::Cheeks,
        Action::Mouth,
        Action::Ears,
        Action::Mark,
        Action::Eyewear,
        Action::Kind,
        Action::Mood,
        Action::Turn,
    ];
    // Someone in the middle of every count, so that a sum would overflow.
    let start = || {
        let mut studio = Studio::new(1);
        studio.apply(Action::Preset(2));
        studio.apply(Action::Mood(1));
        studio.apply(Action::Turn(3));
        let body = &mut studio.who.body;
        (body.height, body.build, body.shoulders) = (0.5, 0.25, 0.75);
        body.hips = 0.5;
        studio
    };
    let presets = start().preset_names().len() as i64;
    for step in steppers {
        for by in [i32::MAX, i32::MIN, i32::MAX - 1, i32::MIN + 1] {
            for slot in Slot::ALL {
                let what = format!("{:?} of the {}", step(by), slot.name());
                let mut studio = start();
                studio.apply(Action::Slot(slot));
                let before = (
                    studio.preset,
                    studio.mood,
                    usize::from(studio.dir().index()),
                );
                studio.apply(step(by));
                // Every count is one of its own values still.
                let body = studio.who.body;
                for measure in [body.height, body.build, body.shoulders, body.hips] {
                    assert!((0.0..=1.0).contains(&measure), "{what}: {measure}");
                }
                assert!(studio.preset < presets as usize, "{what}");
                assert!(studio.mood < MOODS.len(), "{what}");
                assert!((0.0..std::f32::consts::TAU).contains(&studio.orbit));
                let scene = studio.shot([640, 360], 0.0);
                assert!(scene.scene().view_proj.is_finite(), "{what}");
                // The body's measures stop at their ends.
                let end = if by > 0 { 1.0 } else { 0.0 };
                match step(by) {
                    Action::Height(_) => assert_eq!(body.height, end, "{what}"),
                    Action::Build(_) => assert_eq!(body.build, end, "{what}"),
                    Action::Shoulders(_) => assert_eq!(body.shoulders, end, "{what}"),
                    Action::Hips(_) => assert_eq!(body.hips, end, "{what}"),
                    _ => {}
                }
                // What goes round is where as many single steps end.
                let round = |at: usize, n: i64| (at as i64 + i64::from(by)).rem_euclid(n) as usize;
                let now = (
                    studio.preset,
                    studio.mood,
                    usize::from(studio.dir().index()),
                );
                let wanted = match step(by) {
                    Action::Preset(_) => (round(before.0, presets), before.1, before.2),
                    Action::Mood(_) => (before.0, round(before.1, MOODS.len() as i64), before.2),
                    Action::Turn(_) => (before.0, before.1, round(before.2, 8)),
                    _ => before,
                };
                assert_eq!(now, wanted, "{what}");
                // And the same as a step of no more than once round.
                let n = match step(by) {
                    Action::Kind(_) => studio.kinds().len() as i64 + 1,
                    Action::Preset(_) => presets,
                    Action::Mood(_) => MOODS.len() as i64,
                    Action::Turn(_) => 8,
                    Action::Height(_)
                    | Action::Build(_)
                    | Action::Shoulders(_)
                    | Action::Hips(_) => continue,
                    _ => {
                        // The names' own counts: twice the same step is
                        // the step of twice as many, which is in i32.
                        let (mut twice, mut once) = (start(), start());
                        twice.apply(step(by / 2));
                        twice.apply(step(by / 2));
                        once.apply(step(by / 2 * 2));
                        assert_eq!(twice.who, once.who, "{what}");
                        continue;
                    }
                };
                let mut short = start();
                short.apply(Action::Slot(slot));
                short.apply(step(i64::from(by).rem_euclid(n) as i32));
                assert_eq!(short.who, studio.who, "{what}");
                assert_eq!(short.status(), studio.status(), "{what}");
            }
        }
    }
    // Extreme or non-finite public float fields cannot overflow either.
    for extreme in [
        f32::MAX,
        -f32::MAX,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        for by in [1, -1, i32::MAX, i32::MIN] {
            let mut studio = start();
            studio.orbit = extreme;
            studio.who.body = crate::folk::Body {
                height: extreme,
                build: extreme,
                shoulders: extreme,
                hips: extreme,
            };
            // What the panel shows of such a body is one of its names.
            for (_, shown, _) in crate::studio::appearance(&studio.who) {
                assert!(!shown.is_empty());
            }
            studio.apply(Action::Turn(by));
            studio.apply(Action::Height(by));
            studio.apply(Action::Build(by));
            studio.apply(Action::Shoulders(by));
            studio.apply(Action::Hips(by));
            assert!((0.0..std::f32::consts::TAU).contains(&studio.orbit));
            let b = studio.who.body;
            for m in [b.height, b.build, b.shoulders, b.hips] {
                assert!((0.0..=1.0).contains(&m));
            }
        }
    }
}

/// A hood is pulled up and pushed back by its own button and by H: the
/// button is on the wardrobe's tab while a hood is worn (whichever slot
/// is shown) and at no other time, in a high window and a low one; it
/// says which way the hood is, a click or the key turns it the other
/// way and says so, and the picture is another. With no hood on, H
/// changes nothing but what is said. H is the turntable's: in the yard
/// it is nobody's.
#[test]
fn a_hood_is_pulled_up_and_pushed_back_by_its_button_and_by_h() {
    let hooded = Start {
        preset: Some("archer".into()),
        ..Start::default()
    };
    let sprite = |h: &Headless<App>, size: [u32; 2]| {
        let shot = h.game().studio.shot(size, 0.0);
        shot.scene().sprite.unwrap().surface.clone()
    };
    for size in [[1280u32, 720], [320, 200], [640, 240]] {
        let mut h = Headless::at(&config(), app(&hooded), pixels(size), None).unwrap();
        h.frame(FRAME).unwrap();
        assert_eq!(h.game().studio.tab, Tab::Wardrobe);
        let buttons = |h: &Headless<App>| {
            let all = widgets(h).into_iter();
            all.filter(|(_, a)| *a == Action::Hood).count()
        };
        // The archer's hood is down as they come; whichever slot is shown.
        assert_eq!(h.game().studio.hood(), Some(true), "{size:?}");
        assert!(h.game().status().contains("hood=down"));
        for slot in Slot::ALL {
            h.game_mut().studio.apply(Action::Slot(slot));
            h.frame(FRAME).unwrap();
            assert_eq!(buttons(&h), 1, "{size:?} {slot:?}");
            laid_out(&h, size, &format!("hooded, {slot:?}"));
        }
        // A click pulls it up, and another pushes it back.
        let down = sprite(&h, size);
        click(&mut h, Action::Hood);
        assert_eq!(h.game().studio.hood(), Some(false), "{size:?}");
        assert!(h.game().status().contains("hood=up"));
        assert!(h.game().studio.message.contains("pulled up"));
        let up = sprite(&h, size);
        assert_ne!(up, down, "{size:?}: a hood up is another picture");
        laid_out(&h, size, "hood up");
        click(&mut h, Action::Hood);
        assert_eq!(h.game().studio.hood(), Some(true), "{size:?}");
        assert!(h.game().studio.message.contains("pushed back"));
        assert_eq!(sprite(&h, size), down);
        if size[1] >= 540 {
            assert_eq!(h.game().clipped(), 0, "{size:?}");
        }
        // It is the wardrobe's: on no other tab, and gone with the hood.
        for tab in [Tab::Body, Tab::Face] {
            click(&mut h, Action::Tab(tab));
            assert_eq!(buttons(&h), 0, "{size:?} {tab:?}");
        }
        click(&mut h, Action::Tab(Tab::Wardrobe));
        h.game_mut().studio.who.wardrobe.clear(Slot::Head);
        h.frame(FRAME).unwrap();
        assert_eq!(buttons(&h), 0, "{size:?}: no hood, no button");
        assert_eq!(h.game().studio.hood(), None);
        assert!(h.game().status().contains("hood=none"));
        laid_out(&h, size, "bare-headed");
    }
    // H, at the turntable.
    let mut run = Script::new(&config(), || App::new(&hooded), pixels([1280, 720]), false).unwrap();
    say(&mut run, "frames 2");
    assert!(say(&mut run, "status").contains("hood=down"));
    say(&mut run, "key tap KeyH");
    say(&mut run, "wait hood=up 5");
    assert!(say(&mut run, "status").contains("clipped=0"));
    say(&mut run, "key tap KeyH");
    say(&mut run, "wait hood=down 5");
    // In the yard H is nobody's key.
    say(&mut run, "key tap Tab");
    say(&mut run, "wait mode=fps 5");
    say(&mut run, "key tap KeyH");
    say(&mut run, "frames 2");
    assert_eq!(run.game().studio.hood(), Some(true));
    // Someone with no hood: H changes nobody, and says why.
    let mut run = script([1280, 720]);
    say(&mut run, "frames 2");
    let before = run.game().studio.who.clone();
    assert!(say(&mut run, "status").contains("hood=none"));
    say(&mut run, "key tap KeyH");
    say(&mut run, "wait No_hood_is_worn 5");
    assert_eq!(run.game().studio.who, before);
}

/// The material list offers what the part's traits allow and nothing
/// else, and a click on a row crafts the thing so.
#[test]
fn the_list_offers_only_what_can_be_made_and_a_click_makes_it() {
    let mut h = Headless::at(&config(), app(&Start::default()), pixels([1600, 900]), None).unwrap();
    for slot in Slot::ALL {
        h.game_mut().studio.apply(Action::Slot(slot));
        for kind in ItemKind::for_slot(slot) {
            let plain = kind.plain().unwrap();
            assert!(h.game_mut().studio.who.wardrobe.put(slot, plain));
            for (part, spec) in kind.part_specs().iter().enumerate() {
                h.game_mut().studio.apply(Action::Part(part));
                h.frame(FRAME).unwrap();
                let rows: Vec<_> = h.game().ui.targets().map(|(r, a)| (r, *a)).collect();
                let offered: Vec<_> = rows
                    .iter()
                    .filter_map(|(r, a)| match a {
                        Action::Material(m) => Some((*r, *m)),
                        _ => None,
                    })
                    .collect();
                let mut want: Vec<_> = spec.materials().map(|m| Some(m.id)).collect();
                if spec.optional {
                    want.insert(0, None);
                }
                let got: Vec<_> = offered.iter().map(|(_, m)| *m).collect();
                assert_eq!(got, want, "{} {}", kind.name(), spec.name);
                // The last row, clicked.
                let (rect, material) = *offered.last().unwrap();
                h.input(|i| i.moved_to([rect.x + 6.0, rect.y + rect.h / 2.0], true));
                h.input(|i| i.press(Button::Mouse(MouseButton::Left)));
                h.frame(FRAME).unwrap();
                h.input(|i| i.release(Button::Mouse(MouseButton::Left)));
                h.frame(FRAME).unwrap();
                let made = h.game().studio.who.wardrobe.get(slot).unwrap();
                assert_eq!(made.materials()[part], material, "{}", made.display_name());
                assert!(h.game().studio.message.contains(&made.display_name()));
            }
        }
    }
}

/// The part shown is a part of the thing shown: another character's
/// things start at their first part, so a click on a material changes
/// what the list is of, and a part that is not there is never said made.
#[test]
fn another_character_s_things_are_shown_from_their_first_part() {
    let mut h = Headless::at(&config(), app(&Start::default()), pixels([1600, 900]), None).unwrap();
    let changes: [fn(&mut Studio); 3] = [
        |s| {
            while s.who.name != "Abbey Scribe" {
                s.apply(Action::Preset(1));
            }
        },
        |s| s.choose("scribe").unwrap(),
        |s| s.apply(Action::Randomize),
    ];
    for (how, change) in changes.into_iter().enumerate() {
        let studio = &mut h.game_mut().studio;
        studio.choose("trapper").unwrap();
        studio.apply(Action::Slot(Slot::MainHand));
        studio.apply(Action::Part(1));
        assert_eq!(studio.part, 1, "an axe has a haft");
        change(studio);
        assert_eq!(studio.part, 0, "change {how}");
    }
    // The scribe's lantern has one part: a click on a material makes it so.
    let studio = &mut h.game_mut().studio;
    studio.choose("trapper").unwrap();
    studio.apply(Action::Slot(Slot::MainHand));
    studio.apply(Action::Part(1));
    studio.choose("scribe").unwrap();
    let lantern = studio.who.wardrobe.get(Slot::MainHand).unwrap();
    assert_eq!(lantern.kind(), ItemKind::Tool(ToolKind::Lantern));
    assert_eq!(lantern.kind().part_specs().len(), 1);
    h.frame(FRAME).unwrap();
    let other = h.game().ui.targets().find_map(|(r, a)| match a {
        Action::Material(m) if *m != lantern.materials()[0] => Some((r, *m)),
        _ => None,
    });
    let (rect, material) = other.unwrap();
    h.input(|i| i.moved_to([rect.x + 6.0, rect.y + rect.h / 2.0], true));
    h.input(|i| i.press(Button::Mouse(MouseButton::Left)));
    h.frame(FRAME).unwrap();
    h.input(|i| i.release(Button::Mouse(MouseButton::Left)));
    h.frame(FRAME).unwrap();
    let made = h.game().studio.who.wardrobe.get(Slot::MainHand).unwrap();
    assert_eq!(made.materials()[0], material, "{}", made.display_name());
    assert!(h.game().studio.message.starts_with("Crafted"));
    // A part past the thing's last cannot be shown, and were it shown
    // (the field is open) nothing is made and nothing is said made.
    let studio = &mut h.game_mut().studio;
    studio.apply(Action::Part(1));
    assert_eq!(studio.part, 0);
    studio.part = 1;
    studio.apply(Action::Material(lantern.materials()[0]));
    assert_eq!(studio.who.wardrobe.get(Slot::MainHand), Some(made));
    assert!(studio.message.starts_with("That cannot be made"));
}

/// The figure goes on walking and its flame on moving however long the
/// wardrobe has been open: time is taken round, never run out of.
#[test]
fn the_figure_moves_however_late_it_is() {
    for late in [0.0, 120.0, 1000.0, 100_000.0] {
        let mut studio = Studio::new(1);
        studio.choose("scribe").unwrap();
        studio.time = late;
        let mut flames = Vec::new();
        for _ in 0..16 {
            studio.tick(1.0 / 8.0, Walk::default());
            assert_eq!(studio.pose(), crate::folk::Pose::Idle);
            let shot = studio.shot([640, 400], 0.0);
            let sprite = shot.scene().sprite.unwrap().surface.clone();
            if !flames.contains(&sprite) {
                flames.push(sprite);
            }
        }
        assert!(flames.len() >= 2, "{late} s: the lantern's flame is still");
        studio.apply(Action::Walk);
        let mut steps = std::collections::BTreeSet::new();
        for _ in 0..16 {
            studio.tick(1.0 / 16.0, Walk::default());
            match studio.pose() {
                crate::folk::Pose::Walk(step) => steps.insert(step),
                other => panic!("{late} s: walking is {other:?}"),
            };
        }
        assert_eq!(
            steps.into_iter().collect::<Vec<_>>(),
            [0, 1, 2, 3],
            "{late} s: every step of the walk"
        );
    }
}

/// The yard's words go by whether the pointer is held, not by its being
/// asked for: unheld, the way back to the wardrobe is there to click, and
/// a pointer the window refused is asked for again by the next click.
#[test]
fn the_way_back_is_shown_whenever_the_pointer_is_not_held() {
    let start = Start {
        mode: Mode::FirstPerson,
        ..Start::default()
    };
    let mut h = Headless::at(&config(), app(&start), pixels([1280, 720]), None).unwrap();
    let back = |h: &Headless<App>| {
        let mut targets = h.game().ui.targets();
        targets.find_map(|(r, a)| (*a == Action::ToggleMode).then_some(r))
    };
    h.frame(FRAME).unwrap();
    assert!(
        h.game().held && back(&h).is_none(),
        "held: nothing to click"
    );
    // Without the focus the pointer is asked for and not held.
    h.focus(false);
    h.frame(FRAME).unwrap();
    assert!(h.game().looking && !h.game().held);
    assert!(back(&h).is_some(), "unheld: the way back is shown");
    h.focus(true);
    h.frame(FRAME).unwrap();
    assert!(h.game().held && back(&h).is_none(), "held again");
    // Refused with the focus: the asking is dropped and said.
    h.game_mut().answered(true, Capture::Off, true);
    assert!(!h.game().looking && !h.game().held);
    assert!(h.game().studio.message.contains("not held"));
    h.frame(FRAME).unwrap();
    assert_eq!(h.peek().captured, Capture::Off);
    assert_eq!(h.game().clipped(), 0, "{}", h.game().studio.message);
    // A click on the picture asks again; one on the way back goes back.
    let click = |h: &mut Headless<App>, at: [f32; 2]| {
        h.input(|i| i.moved_to(at, true));
        h.input(|i| i.press(Button::Mouse(MouseButton::Left)));
        h.frame(FRAME).unwrap();
        h.input(|i| i.release(Button::Mouse(MouseButton::Left)));
        h.frame(FRAME).unwrap();
    };
    click(&mut h, [640.0, 400.0]);
    assert!(h.game().looking && h.game().held, "a click asks again");
    assert!(h.game().studio.using.is_none(), "and is not a blow");
    h.game_mut().answered(true, Capture::Off, true);
    h.frame(FRAME).unwrap();
    let rect = back(&h).unwrap();
    click(&mut h, [rect.x + rect.w / 2.0, rect.y + rect.h / 2.0]);
    assert_eq!(h.game().studio.mode, Mode::Turntable);
    assert!(!h.game().held);
}

/// In the yard, the right thing used on each prop does its work, by the
/// keys a player has: Space, and the blow lands part way through.
#[test]
fn each_prop_answers_the_right_tool_in_first_person() {
    let start = Start {
        mode: Mode::FirstPerson,
        ..Start::default()
    };
    let mut h = Headless::at(&config(), app(&start), pixels([1280, 720]), None).unwrap();
    let jobs = [
        (Target::Log, ToolKind::WoodAxe, u32::from(CHOPS), "log=4/4"),
        (Target::Ore, ToolKind::Pickaxe, u32::from(BLOWS), "ore=4/4"),
        (
            Target::Soil,
            ToolKind::Hoe,
            u32::from(ROWS_TILLED),
            "soil=4/4",
        ),
        (
            Target::Chest,
            ToolKind::Lockpick,
            u32::from(PINS),
            "chest=3/3",
        ),
        (Target::Dummy, ToolKind::ArmingSword, 2, "dummy=2"),
        (Target::Alcove, ToolKind::Lantern, 1, "alcove=lit"),
    ];
    for (target, kind, uses, done) in jobs {
        let studio = &mut h.game_mut().studio;
        studio.face(target);
        assert!(studio.who.wardrobe.put(Slot::MainHand, tool(kind)));
        h.frame(FRAME).unwrap();
        assert_eq!(
            h.game().studio.aim(),
            Some(target),
            "{} is in reach",
            target.name()
        );
        assert!(!h.game().status().contains(done) || target == Target::Alcove);
        for _ in 0..uses {
            h.input(|i| i.press(Button::Key(KeyCode::Space)));
            h.frame(FRAME).unwrap();
            h.input(|i| i.release(Button::Key(KeyCode::Space)));
            assert!(
                h.game().studio.using.is_some(),
                "Space uses the {}",
                kind.name()
            );
            for _ in 0..45 {
                h.frame(FRAME).unwrap();
            }
            assert!(h.game().studio.using.is_none(), "a use ends");
        }
        let status = h.game().status();
        assert!(
            status.contains(done),
            "{} on the {}: {status}",
            kind.name(),
            target.name()
        );
        assert_eq!(h.game().clipped(), 0, "{}", h.game().studio.message);
    }
    // The wrong thing does nothing but say so, and R mends the yard.
    let studio = &mut h.game_mut().studio;
    studio.apply(Action::Mend);
    studio.face(Target::Log);
    assert!(
        studio
            .who
            .wardrobe
            .put(Slot::MainHand, tool(ToolKind::Lockpick))
    );
    h.input(|i| i.press(Button::Key(KeyCode::Space)));
    for _ in 0..45 {
        h.frame(FRAME).unwrap();
    }
    let status = h.game().status();
    assert!(
        status.contains("log=0/4") && status.contains("axe"),
        "{status}"
    );
}

/// The same studio gives the same frame: nothing in a shot is random.
#[test]
fn a_shot_is_a_rule_of_the_state() {
    for mode in [Mode::Turntable, Mode::FirstPerson] {
        let start = Start {
            mode,
            preset: Some("locksmith".into()),
            light: Some("crypt".into()),
            ..Start::default()
        };
        let (a, b) = (app(&start), app(&start));
        let shots = (
            a.studio.shot([1280, 720], 300.0),
            b.studio.shot([1280, 720], 300.0),
        );
        let (first, second) = (shots.0.scene(), shots.1.scene());
        assert_eq!(first.mesh, second.mesh);
        assert_eq!(first.view_proj, second.view_proj);
        assert_eq!(first.lights, second.lights);
        assert_eq!(
            first.sprite.map(|s| s.surface.clone()),
            second.sprite.map(|s| s.surface.clone())
        );
        // A torch and a carried lantern: both lamps burn in the crypt.
        assert!(
            first
                .lights
                .lamps
                .iter()
                .all(|l| l.colour.max_element() > 0.5)
        );
        assert!(palette::holds(first.lights.sky));
    }
}

/// What LOOK.md promises of the picture, asked of real pixels: every one
/// of them is a palette colour, they come in whole squares of `k x k`, and
/// the picture is of something. Both modes, three lights.
#[test]
fn the_picture_is_palette_colours_in_whole_squares() {
    let Some(gpu) = device() else { return };
    let format = gpu::wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(&gpu, format);
    let mut pictures = Vec::new();
    for (mode, light, style) in [
        (Mode::Turntable, "noon", Style::Anime),
        (Mode::Turntable, "dusk", Style::Anime),
        (Mode::Turntable, "crypt", Style::Anime),
        (Mode::FirstPerson, "noon", Style::Anime),
        (Mode::FirstPerson, "crypt", Style::Anime),
        (Mode::Turntable, "noon", Style::Classic),
        (Mode::Turntable, "noon", Style::Manga),
    ] {
        let start = Start {
            mode,
            preset: Some("knight".into()),
            light: Some(light.into()),
            ..Start::default()
        };
        let size = [640u32, 600];
        let (k, [sw, sh]) = small(size);
        assert_eq!((k, sw, sh), (2, 320, 300));
        let mut studio = app(&start).studio;
        studio.style = style;
        let shot = studio.shot(size, 0.0);
        let picture = Picture::with_format(&gpu, size, format);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer
            .draw(&gpu, &mut encoder, (&picture.view, size), &shot.scene())
            .unwrap();
        gpu.queue.submit([encoder.finish()]);
        let bytes = picture.pixels(&gpu).unwrap();
        gpu.check().unwrap();
        let at = |x: u32, y: u32| {
            let i = ((y * size[0] + x) * 4) as usize;
            [bytes[i], bytes[i + 1], bytes[i + 2]]
        };
        let mut seen = std::collections::BTreeSet::new();
        for y in 0..sh {
            for x in 0..sw {
                let colour = at(x * k, y * k);
                // The round trip through linear light may cost a byte one.
                let pressed = palette::quantize(colour);
                let off = colour.iter().zip(pressed).map(|(a, b)| a.abs_diff(b)).max();
                assert!(
                    off <= Some(1),
                    "{mode:?} {light}: {colour:?} at {x},{y} is no palette colour"
                );
                seen.insert(pressed);
                for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                    assert_eq!(at(x * k + dx, y * k + dy), colour, "a pixel is one square");
                }
            }
        }
        if style == Style::Manga {
            assert!(seen.len() >= 4, "ink, paper and midtones");
            assert!(
                seen.iter()
                    .all(|c| palette::nearest(*c).0 == crate::folk::Ramp::Stone)
            );
        } else {
            assert!(
                (8..=64).contains(&seen.len()),
                "{mode:?} {light}: {} colours",
                seen.len()
            );
        }
        pictures.push(bytes);
    }
    for (a, first) in pictures.iter().enumerate() {
        for second in pictures.iter().skip(a + 1) {
            assert!(first != second, "two lights or modes gave one picture");
        }
    }
}

/// A picture of any size is drawn, down to one pixel, in both modes (the
/// walker's has no shadow to be under), and is palette colours still.
#[test]
fn the_smallest_pictures_are_drawn_too() {
    let Some(gpu) = device() else { return };
    let format = gpu::wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(&gpu, format);
    for mode in [Mode::Turntable, Mode::FirstPerson] {
        let start = Start {
            mode,
            light: Some("crypt".into()),
            ..Start::default()
        };
        let studio = app(&start).studio;
        for size in [[1u32, 1], [16, 16], [3, 200], [200, 3]] {
            let shot = studio.shot(size, panel::width(mode, size));
            let picture = Picture::with_format(&gpu, size, format);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            renderer
                .draw(&gpu, &mut encoder, (&picture.view, size), &shot.scene())
                .unwrap();
            gpu.queue.submit([encoder.finish()]);
            let bytes = picture.pixels(&gpu).unwrap();
            gpu.check().unwrap();
            assert_eq!(bytes.len(), (size[0] * size[1] * 4) as usize);
            for &[r, g, b, _] in bytes.as_chunks::<4>().0 {
                let colour = [r, g, b];
                let pressed = palette::quantize(colour);
                let off = colour.iter().zip(pressed).map(|(a, b)| a.abs_diff(b)).max();
                assert!(
                    off <= Some(1),
                    "{mode:?} {size:?}: {colour:?} is no palette colour"
                );
            }
        }
    }
}

/// The whole path a screenshot takes: a scripted run with pictures on
/// draws the frame offscreen and saves a PNG of the size asked.
#[test]
fn a_scripted_run_saves_its_frames_as_pictures() {
    if device().is_none() {
        return;
    }
    let folder = std::env::temp_dir().join(format!("wardrobe-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (name, mode) in [("turntable", Mode::Turntable), ("fps", Mode::FirstPerson)] {
        let start = Start {
            mode,
            ..Start::default()
        };
        let mut run =
            Script::new(&config(), || App::new(&start), pixels([960, 600]), true).unwrap();
        let path = folder.join(format!("{name}.png"));
        say(&mut run, "frames 2");
        let answer = say(&mut run, &format!("shot {}", path.display()));
        assert!(answer.starts_with("ok shot"), "{answer}");
        let png = std::fs::read(&path).unwrap();
        assert_eq!(window::png::size(&png), Some([960, 600]));
        assert!(png.len() > 2000, "{name}: a picture of something");
        // Using what is held goes on drawing.
        say(&mut run, "key tap Space");
        say(&mut run, "frames 20");
        say(&mut run, &format!("shot {}", path.display()));
        assert_ne!(
            std::fs::read(&path).unwrap(),
            png,
            "{name}: the use is seen"
        );
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// What takes both hands keeps the off hand empty, and the panel says
/// so: the slot is marked and shown locked, its stepper changes nothing
/// and says why, and it is never offered a thing that takes both hands.
/// A one-handed thing in the main hand frees it; a two-handed one put
/// there empties it again.
#[test]
fn the_off_hand_is_locked_by_what_takes_both_hands() {
    let mut h = Headless::at(&config(), app(&Start::default()), pixels([1600, 900]), None).unwrap();
    let both = |h: &Headless<App>| {
        let w = &h.game().studio.who.wardrobe;
        w.main_hand().is_some_and(|t| t.kind().two_handed()) && w.off_hand().is_some()
    };
    // The trapper's axe is in both hands.
    let studio = &mut h.game_mut().studio;
    assert!(studio.both_hands().is_some());
    studio.apply(Action::Slot(Slot::OffHand));
    for kind in studio.kinds() {
        let ItemKind::Tool(kind) = kind else {
            panic!("a hand holds tools");
        };
        assert!(!kind.two_handed(), "{} is offered", kind.name());
    }
    for by in [1, -1, 3] {
        studio.apply(Action::Kind(by));
        assert_eq!(studio.who.wardrobe.off_hand(), None);
        assert!(studio.message.contains("Both hands"), "{}", studio.message);
    }
    h.frame(FRAME).unwrap();
    assert_eq!(h.game().clipped(), 0, "the lock is said in full");
    // No row of materials is there to click for a slot that is locked.
    let offered = |h: &Headless<App>| {
        let mut targets = h.game().ui.targets();
        targets.any(|(_, a)| matches!(a, Action::Material(_)))
    };
    assert!(!offered(&h));
    // A hammer frees the other hand, and a lantern goes in it.
    let studio = &mut h.game_mut().studio;
    assert!(
        studio
            .who
            .wardrobe
            .put(Slot::MainHand, tool(ToolKind::Hammer))
    );
    studio.apply(Action::Kind(1));
    assert!(
        studio.who.wardrobe.off_hand().is_some(),
        "{}",
        studio.message
    );
    h.frame(FRAME).unwrap();
    assert!(offered(&h) && !both(&h));
    // Every kind the main hand can be stepped to: the law holds at each,
    // and what took both hands said that it emptied the other.
    let studio = &mut h.game_mut().studio;
    studio.apply(Action::Slot(Slot::MainHand));
    for _ in 0..=ToolKind::ALL.len() {
        let had = studio.who.wardrobe.off_hand().is_some();
        studio.apply(Action::Kind(1));
        let w = &studio.who.wardrobe;
        let two = w.main_hand().is_some_and(|t| t.kind().two_handed());
        assert!(!(two && w.off_hand().is_some()));
        if two && had {
            assert!(studio.message.contains("both hands"), "{}", studio.message);
        }
        if !two && w.off_hand().is_none() {
            assert!(
                studio
                    .who
                    .wardrobe
                    .put(Slot::OffHand, tool(ToolKind::Lantern))
            );
        }
    }
    for seed in 0..40 {
        h.game_mut().studio.apply(Action::Randomize);
        assert!(!both(&h), "randomized {seed} times");
    }
    h.frame(FRAME).unwrap();
    assert_eq!(h.game().clipped(), 0);
}

/// The figure on the turntable is drawn crisp: its sprite faces the eye
/// squarely and is as far off as makes one texel a whole number of the
/// small picture's pixels, the same number across as up, whatever the
/// window and however the wheel has been turned. As the wardrobe opens
/// the whole sprite is in the picture and fills more than half of its
/// height: as many whole pixels to the texel as fit, which of a picture
/// of `sh` rows is `floor(sh / 144) * 144` rows, more than half of `sh`
/// wherever one fits at all.
#[test]
fn the_turntable_s_figure_is_whole_texels_and_fills_the_view() {
    let [tw, th] = crate::folk::SPRITE_SIZE.map(|v| v as f32);
    let mut sizes = std::collections::BTreeSet::new();
    for size in [
        [1280u32, 720],
        [1280, 721],
        [1600, 900],
        [1920, 1080],
        [2560, 1440],
        [960, 540],
    ] {
        let (_, [sw, sh]) = small(size);
        let mut studio = Studio::new(1);
        for (step, turn) in [0.0, 0.4, -0.3, 2.0, -0.2, -5.0, 0.7]
            .into_iter()
            .enumerate()
        {
            let walk = Walk {
                zoom: turn,
                orbit: 0.37 * step as f32,
                ..Walk::default()
            };
            studio.tick(0.016, walk);
            let shot = studio.shot(size, 0.0);
            let scene = shot.scene();
            let Place::World {
                origin,
                across,
                upward,
                ..
            } = scene.sprite.unwrap().place
            else {
                panic!("the figure stands in the world");
            };
            // The sprite's corners in the small picture's pixels.
            let pixel = |at: glam::Vec3| {
                let clip = scene.view_proj.project_point3(at);
                glam::Vec2::new(clip.x * sw as f32 / 2.0, clip.y * sh as f32 / 2.0)
            };
            let wide = pixel(origin + across) - pixel(origin);
            let high = pixel(origin + upward) - pixel(origin);
            let what = format!("{size:?} at zoom {}", studio.zoom);
            assert!(
                wide.y.abs() < 0.01 && high.x.abs() < 0.01,
                "{what}: it is level"
            );
            let (per_x, per_y) = (wide.x / tw, high.y / th);
            let whole = per_x.round();
            assert!(
                whole >= 1.0 && (per_x - whole).abs() < 0.01 && (per_y - whole).abs() < 0.01,
                "{what}: {per_x} by {per_y} pixels to a texel"
            );
            assert_eq!(whole as u32, texel_pixels(studio.zoom, sh), "{what}");
            sizes.insert((size, whole as u32));
            let (low, top) = (pixel(origin).y, pixel(origin + upward).y);
            let half = sh as f32 / 2.0;
            // Centred vertically on a pixel edge at every zoom, even when
            // zoomed past the small picture's height.
            assert!(
                (low + half - (low + half).round()).abs() < 0.01,
                "{what}: {low}"
            );
            assert!((low + top).abs() <= 1.01, "{what}: {low}..{top}");
            if step == 0 {
                // As it opens: all of it, and more than half the height.
                assert!(
                    low >= -half - 0.01 && top <= half + 0.01,
                    "{what}: {low}..{top}"
                );
                assert!(sh >= crate::folk::SPRITE_SIZE[1], "{what}: a texel has a pixel");
                assert!(high.y >= 0.5 * sh as f32, "{what}: {} of {sh} rows", high.y);
            }
        }
        // The wheel changes the size: more than one whole size is seen.
        let seen = sizes.iter().filter(|(of, _)| *of == size).count();
        assert!(seen >= 2, "{size:?}: {seen} sizes");
    }
}

/// The first-person hands are laid over the view with all of the sprite
/// in it: in the middle, on the view's bottom edge, the sprite's own
/// shape, and no part of it past any edge. In a view as wide as the
/// sprite's shape or wider (every usual window) that is the whole height
/// of the view, so nothing in the sprite is cut off part way up it,
/// because the sprite's top is the view's; in a tall, narrow window it is
/// the whole width, so no hand is cut off at the side.
#[test]
fn the_first_person_hands_are_whole_in_any_window() {
    let [tw, th] = crate::folk::FIRST_PERSON_SIZE;
    let wide = [[1280u32, 720], [1600, 900], [1920, 1080], [960, 540]];
    let square = [[1024u32, 768], [640, 480]];
    let tall = [[640u32, 1080], [640, 600], [450, 900]];
    for size in wide.into_iter().chain(square).chain(tall) {
        let (_, [sw, sh]) = small(size);
        let start = Start {
            mode: Mode::FirstPerson,
            preset: Some("miner".into()),
            ..Start::default()
        };
        let mut studio = app(&start).studio;
        for moment in 0..4 {
            if moment == 1 {
                studio.apply(Action::Use);
            }
            studio.tick(0.1, Walk::default());
            let shot = studio.shot(size, 0.0);
            let Place::Screen { rect, .. } = shot.scene().sprite.unwrap().place else {
                panic!("the hands are over the picture");
            };
            let [left, bottom, right, top] = rect;
            assert_eq!(rect, hands_rect([tw, th], [sw, sh]));
            assert!(
                left >= -1.0 && right <= 1.0 && bottom == -1.0 && top <= 1.0,
                "{size:?}: {rect:?} is cut off"
            );
            assert!(
                (left + right).abs() * sw as f32 <= 2.0,
                "{size:?}: in the middle"
            );
            // The sprite's own shape, within a pixel, and as large as
            // the view has room for: all of its height or all of its
            // width.
            let across = (right - left) / 2.0 * sw as f32;
            let up = (top - bottom) / 2.0 * sh as f32;
            let wanted = up * tw as f32 / th as f32;
            assert!((across - wanted).abs() <= 1.0, "{size:?}: {across} by {up}");
            if sw * th >= sh * tw {
                assert_eq!(top, 1.0, "{size:?}: all of the height");
            } else {
                assert_eq!((left, right), (-1.0, 1.0), "{size:?}: all of the width");
                assert!(top < 1.0, "{size:?}");
            }
            let sprite = shot.scene().sprite.unwrap().surface.clone();
            assert_eq!([sprite.width, sprite.height], [tw, th]);
        }
    }
    // The windows that are named: wide ones the whole height, the tall
    // one the whole width.
    for size in wide {
        let [_, _, _, top] = hands_rect([tw, th], small(size).1);
        assert_eq!(top, 1.0, "{size:?}");
    }
    let [left, bottom, right, top] = hands_rect([tw, th], small([640, 1080]).1);
    assert_eq!((left, bottom, right), (-1.0, -1.0, 1.0));
    assert!(top < 0.0, "a third of that height: {top}");
    // And a view or a sprite of no size at all is still a place.
    for rect in [hands_rect([0, 0], [0, 0]), hands_rect([tw, th], [1, 4000])] {
        assert!(rect.iter().all(|v| (-1.0..=1.0).contains(v)), "{rect:?}");
    }
}

/// A texel of the turntable's figure is a whole number of pixels, one at
/// least and two more than fit at most, however far off or near the eye
/// is asked to be and however few rows there are: no number asked for
/// (the greatest, the least, none at all) is past what the count holds.
#[test]
fn a_texel_s_pixels_are_counted_for_any_zoom_asked() {
    let zooms = [
        -f32::MAX,
        f32::MAX,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MIN_POSITIVE,
        0.0,
        -1.0,
        1.0e30,
    ];
    for rows in [0u32, 1, 143, 144, 287, 288, 300, 540, u32::MAX] {
        let fits = (rows / crate::folk::SPRITE_SIZE[1]).max(1);
        let at_first = texel_pixels(Studio::new(1).zoom, rows);
        assert_eq!(at_first, fits, "{rows} rows");
        for zoom in zooms {
            let pixels = texel_pixels(zoom, rows);
            let what = format!("zoom {zoom} in {rows} rows: {pixels}");
            assert!((1..=fits.saturating_add(2)).contains(&pixels), "{what}");
            if !zoom.is_finite() {
                assert_eq!(pixels, at_first, "{what}: as at first");
            }
            let off = crate::studio::crisp(zoom, rows);
            assert!(off.is_finite() && off >= 0.0, "{what}: {off} off");
        }
        // The nearest and the furthest that can be asked for.
        assert_eq!(texel_pixels(-f32::MAX, rows), fits.saturating_add(2));
        assert_eq!(texel_pixels(f32::MAX, rows), 1);
    }
    // Nearer is never fewer pixels.
    let steps: Vec<u32> = (-40..=40)
        .map(|k| texel_pixels(k as f32 * 0.25, 300))
        .collect();
    assert!(steps.windows(2).all(|pair| pair[0] >= pair[1]), "{steps:?}");
}

/// A bow takes its time: drawn, held, let go and another arrow nocked,
/// and the shot is loosed part way through, as the hands' picture shows
/// it. On the turntable the figure goes through the same moments.
#[test]
fn a_bow_is_drawn_and_loosed_in_its_own_time() {
    let mut studio = Studio::new(1);
    studio.choose("archer").unwrap();
    assert_eq!(
        studio.who.wardrobe.off_hand(),
        None,
        "a bow takes both hands"
    );
    studio.apply(Action::Use);
    let mut poses = Vec::new();
    let mut loosed_at = None;
    for frame in 0..200 {
        studio.tick(1.0 / 60.0, Walk::default());
        let Some(phase) = studio.using else { break };
        if loosed_at.is_none() && studio.message.contains("draw a bow") {
            loosed_at = Some(phase);
        }
        if poses.last() != Some(&studio.pose()) {
            poses.push(studio.pose());
        }
        assert!(frame < 150, "the use ends");
    }
    let loosed_at = loosed_at.unwrap();
    assert!((0.6..0.66).contains(&loosed_at), "loosed at {loosed_at}");
    let moments: Vec<_> = [0, 1, 2, 0].map(crate::folk::Pose::Use).into();
    assert_eq!(poses, moments, "nocked, drawn, let go, nocked again");
}

#[test]
fn turntable_views_share_only_matching_rasters_and_keep_the_ground_anchor() {
    let size = [1280, 720];
    let mut studio = Studio::new(1);
    let first = studio.shot(size, 0.0);
    studio.tick(
        0.05,
        Walk {
            orbit: 0.1,
            elevation: 0.1,
            ..Walk::default()
        },
    );
    studio.apply(Action::Mood(1));
    let next = studio.shot(size, 0.0);
    let a = first.scene().sprite.unwrap();
    let b = next.scene().sprite.unwrap();
    assert!(std::sync::Arc::ptr_eq(a.surface, b.surface));
    for elevation in crate::folk::Elevation::ALL {
        studio.elevation = elevation.radians();
        let shot = studio.shot(size, 0.0);
        let scene = shot.scene();
        let draw = scene.sprite.unwrap();
        let Place::World {
            origin,
            across,
            upward,
            basis,
        } = draw.place
        else {
            panic!("world sprite")
        };
        assert!(basis.is_finite() && (basis.determinant() - 1.0).abs() < 1e-5);
        assert!(scene.view_proj.is_finite());
        if studio.elevation >= 0.0 {
            let [x, y] = studio.dir().anchor();
            let feet = origin
                + across * (x / draw.surface.width as f32)
                + upward * (1.0 - y / draw.surface.height as f32);
            let project = |point| scene.view_proj.project_point3(point).truncate();
            assert!(project(feet).distance(project(crate::room::PLINTH)) < 1e-4);
        } else {
            assert!(scene.mesh.is_empty());
        }
    }
    studio.sheet = true;
    let sheet = studio.shot(size, 0.0);
    let grid = sheet.scene().sprite.unwrap().surface;
    for row in 0..5 {
        for column in 0..8 {
            let xs = column * grid.width / 8..(column + 1) * grid.width / 8;
            let mut ys = row * grid.height / 5..(row + 1) * grid.height / 5;
            assert!(ys.any(|y| xs.clone().any(|x| grid.texel(x, y).is_some())));
        }
    }
}

#[test]
fn sheet_tiles_open_their_view_and_repeated_steps_reuse_the_sheet() {
    let size = [1280, 720];
    let mut h = Headless::at(&config(), app(&Start::default()), pixels(size), None).unwrap();
    h.frame(FRAME).unwrap();
    click(&mut h, Action::Sheet);
    let targets = widgets(&h);
    let views = targets
        .iter()
        .filter_map(|(rect, action)| match action {
            Action::Inspect(dir) => Some((rect, *dir)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(views.len(), 40);
    let panel = panel::width(Mode::Turntable, size);
    let (sheet, grid) = h.game().studio.sheet_layout(size, panel);
    for (rect, dir) in views {
        assert!(grid.contains((rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)));
        click(&mut h, Action::Inspect(dir));
        assert!(!h.game().studio.sheet);
        assert_eq!(h.game().studio.dir(), dir);
        click(&mut h, Action::Sheet);
    }
    let studio = &mut h.game_mut().studio;
    studio.walking = true;
    let first = studio.sheet_layout(size, panel).0;
    assert!(!std::sync::Arc::ptr_eq(&first, &sheet));
    for _ in 0..4 {
        studio.time += 1.0 / 6.0;
        let _ = studio.sheet_layout(size, panel);
    }
    assert!(std::sync::Arc::ptr_eq(
        &first,
        &studio.sheet_layout(size, panel).0
    ));
}
