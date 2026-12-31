//! The host played by commands: what the mouse does on the map and on
//! panels, the camera's limits, and pictures where there is a GPU.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use board::{
    Board, Borders, Cx, Event, Field, FieldLook, Hand, Map, Now, Phase, Play, Reading, Region,
    RegionMap, Regions, Setup, State, Style, Ui, earth, shown,
};
use engine::geo::{Feed, Projection, Side, shapes::Area, surface::Ramp};
use gpu::Rect;
use std::sync::Arc;
use window::MouseButton;

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Go,
    Port,
}

#[derive(Default)]
struct Log {
    draws: bool,
    events: Vec<Event<Act>>,
    ticks: u32,
    centre: (f64, f64),
}

impl Board for Log {
    type Act = Act;
    fn layers(&mut self, map: &mut Map<'_>) -> Result<(), String> {
        map.rivers(1, 4, shown(0x3080c0, 0.8), 1.5);
        map.regions("who", 2, &RegionMap::countries(), Borders::default());
        let ramp = Ramp {
            stops: vec![(0.0, [0.0; 4]), (1.0, [1.0, 0.3, 0.1, 0.6])],
        };
        let look = FieldLook {
            reading: Reading::Ramp {
                ramp,
                iso: 0.5,
                every: 0.0,
            },
            line: shown(0xffffff, 1.0),
            line_px: 2.0,
            glow_px: 8.0,
            on_land: false,
        };
        map.field("heat", 3, [40, 40], [60.0, 20.0, -20.0, 60.0], look);
        map.areas("zones", 4);
        Ok(())
    }
    fn event(&mut self, event: Event<Act>, _: &mut Cx<'_>) {
        self.events.push(event);
    }
    fn tick(&mut self, cx: &mut Cx<'_>) {
        self.ticks += 1;
        if let Some(f) = cx.layer::<Field>("heat") {
            let t = self.ticks as f32 * 0.05;
            let values: Vec<f32> = (0..1600)
                .map(|i| (((i % 40) as f32 - 20.0) * 0.1 + t).sin() * 0.5 + 0.5)
                .collect();
            f.set(&values, 0.05);
        }
        if let Some(r) = cx.layer::<Regions>("who") {
            let looks: Vec<Region> = (0..=earth::earth().countries.len() as u32)
                .map(|i| Region {
                    colour: shown(0x406080 + i * 0x0503, 0.5),
                    owner: i / 2 + 1,
                    ..Region::default()
                })
                .collect();
            r.set(&looks);
        }
    }
    fn frame(&mut self, cx: &mut Cx<'_>, _: f32) {
        *cx.hand = if self.draws { Hand::Draw } else { Hand::Pan };
        if self.ticks == 1 {
            let zone = Area::circle(45.0, 10.0, 400.0, [1.0, 0.2, 0.1, 0.5], [1.0; 4]);
            cx.feed("zones", Feed::Areas(Arc::new(vec![zone])));
        }
        let mid = cx.size.map(|v| v as f32 * 0.5);
        self.centre = cx.view.pick(cx.size, mid).unwrap_or_default();
    }
    fn draw(&mut self, ui: &mut Ui<Act>, _: &Now) {
        if let Some(at) = ui.at(36.1, -5.3) {
            ui.spot(at, 8.0, Act::Port);
        }
        let r = ui.panel(Rect::new(0.0, 0.0, 200.0, 100.0));
        ui.button(r, "Go on", State::Plain, Act::Go);
    }
}

fn setup(proj: Projection) -> Setup {
    let mut view = Side::new(proj, 42.0, 12.0);
    view.zoom = 2.0;
    Setup {
        view,
        zoom: [1.0, 5.0],
        bounds: Some([55.0, 30.0, -10.0, 40.0]),
        style: Style::PAPER,
        ..Setup::new("test", "Test")
    }
}

fn play(proj: Projection, draws: bool) -> Play<Log> {
    let make = || {
        Ok(Log {
            draws,
            ..Log::default()
        })
    };
    let mut p = Play::new(setup(proj), make, "1200x900".parse().unwrap(), false).unwrap();
    p.say("frames 3").unwrap();
    p
}

fn all(p: &mut Play<Log>, lines: &[&str]) {
    for l in lines {
        p.say(l).unwrap();
    }
}

fn near(a: (f64, f64), b: (f64, f64), km: f64) -> bool {
    earth::distance_km(a, b) < km
}

#[test]
fn a_click_on_the_map_is_the_place_under_it() {
    for proj in [
        Projection::Globe,
        Projection::Lambert,
        Projection::EqualEarth,
    ] {
        let mut p = play(proj, false);
        all(
            &mut p,
            &["cursor @48.85,2.35", "mouse tap left", "frames 2"],
        );
        all(
            &mut p,
            &["cursor @41.9,12.5", "mouse tap right", "frames 2"],
        );
        let clicks: Vec<_> = p
            .game()
            .events
            .iter()
            .map(|e| match e {
                Event::Click { at, button, .. } => (*at, *button),
                e => panic!("{e:?}"),
            })
            .collect();
        assert_eq!(clicks.len(), 2, "{proj:?}");
        assert!(near(clicks[0].0, (48.85, 2.35), 5.0), "{clicks:?}");
        assert!(near(clicks[1].0, (41.9, 12.5), 5.0), "{clicks:?}");
        assert_eq!(clicks[1].1, MouseButton::Right);
    }
}

#[test]
fn a_panel_and_a_port_take_their_clicks_from_the_map() {
    let mut p = play(Projection::Lambert, false);
    all(&mut p, &["cursor #Go_on", "mouse tap left", "frames 2"]);
    all(&mut p, &["cursor 5 5", "mouse tap left", "frames 2"]);
    all(&mut p, &["cursor @36.1,-5.3", "mouse tap left", "frames 2"]);
    let want = [Event::Press(Act::Go), Event::Press(Act::Port)];
    assert_eq!(p.game().events, want);
    assert!(p.say("cursor #Nothing").is_err());
}

const DRAG: [&str; 8] = [
    "mouse down left",
    "frames 1",
    "cursor @45,15",
    "frames 1",
    "cursor @44,18",
    "frames 1",
    "mouse up left",
    "frames 1",
];

#[test]
fn a_drag_pans_or_draws_and_is_never_a_click() {
    let mut p = play(Projection::Lambert, false);
    let was = p.game().centre;
    p.say("cursor @46,8").unwrap();
    all(&mut p, &DRAG);
    assert_eq!(p.game().events, []);
    assert!(!near(p.game().centre, was, 100.0), "it moved");

    let mut p = play(Projection::Lambert, true);
    let was = p.game().centre;
    p.say("cursor @46,8").unwrap();
    all(&mut p, &DRAG);
    assert!(near(p.game().centre, was, 1.0), "it stayed");
    let Some(Event::Stroke { path, phase, .. }) = p.game().events.last() else {
        panic!("{:?}", p.game().events);
    };
    assert_eq!(*phase, Phase::Done);
    assert!(near(path[0], (46.0, 8.0), 8.0));
    assert!(near(*path.last().unwrap(), (44.0, 18.0), 8.0));

    p.say("cursor @46,8").unwrap();
    all(&mut p, &DRAG[..6]);
    all(
        &mut p,
        &["key tap Escape", "frames 1", "mouse up left", "frames 1"],
    );
    let last = p.game().events.last();
    assert!(
        matches!(
            last,
            Some(Event::Stroke {
                phase: Phase::Dropped,
                ..
            })
        ),
        "Escape gives it up, and says nothing more: {last:?}"
    );
}

#[test]
fn the_wheel_keeps_the_place_under_the_mouse() {
    for proj in [Projection::Globe, Projection::Lambert] {
        let mut p = play(proj, false);
        all(&mut p, &["cursor @46,8", "wheel 0 3", "frames 60"]);
        // The mouse did not move: a click is still where it pointed.
        all(&mut p, &["mouse tap left", "frames 2"]);
        let Some(Event::Click { at, .. }) = p.game().events.last() else {
            panic!("{proj:?}: no click");
        };
        assert!(near(*at, (46.0, 8.0), 15.0), "{proj:?}: {at:?}");
    }
}

#[test]
fn the_camera_keeps_within_its_bounds() {
    for proj in [
        Projection::Globe,
        Projection::Lambert,
        Projection::EqualEarth,
    ] {
        let mut p = play(proj, false);
        for key in ["ArrowUp", "ArrowRight", "ArrowDown", "ArrowLeft"] {
            p.say(&format!("key down {key}")).unwrap();
            for _ in 0..30 {
                p.say("frames 10").unwrap();
                let (lat, lon) = p.game().centre;
                let inside = (29.9..55.1).contains(&lat) && (-10.1..40.1).contains(&lon);
                assert!(inside, "{proj:?} {key}: {lat} {lon}");
            }
            p.say(&format!("key up {key}")).unwrap();
        }
    }
}

/// The bytes of a picture (RGBA) of `game` after `frames`, or `None` with no
/// GPU.
fn picture<B: Board>(setup: Setup, game: B, frames: u32, name: &str) -> Option<Vec<[u8; 4]>> {
    let Ok(g) = gpu::Gpu::headless(&gpu::Options::default()) else {
        println!("no GPU: no picture");
        return None;
    };
    println!("drawn by {}", g.adapter.name);
    let dir = std::env::temp_dir().join(format!("board-{name}-{}", std::process::id()));
    let size = "480x360".parse().unwrap();
    let mut p = Play::new(setup, || Ok(game), size, true).unwrap();
    p.pictures_in(dir.to_str().unwrap()).unwrap();
    p.say(&format!("frames {frames}")).unwrap();
    p.say("shot map").unwrap();
    let file = std::fs::File::open(dir.join("map.png")).unwrap();
    let mut r = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let mut bytes = vec![0; r.output_buffer_size().unwrap()];
    r.next_frame(&mut bytes).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    Some(bytes.as_chunks::<4>().0.to_vec())
}

/// With a GPU: a picture of every layer that is neither blank nor all one
/// colour. (Without one it says so and passes.)
#[test]
fn a_picture_shows_the_map() {
    let Some(pixels) = picture(setup(Projection::Globe), Log::default(), 8, "all") else {
        return;
    };
    let mut seen = std::collections::BTreeMap::new();
    for px in &pixels {
        *seen
            .entry([px[0] / 16, px[1] / 16, px[2] / 16])
            .or_insert(0) += 1;
    }
    let most = seen.values().max().copied().unwrap_or(0);
    assert!(seen.len() > 20, "{} colours", seen.len());
    assert!(most < 480 * 360 * 2 / 3, "mostly one colour");
}

/// A red zone about (lat, lon) and nothing else.
struct Zone(f64, f64);

impl Board for Zone {
    type Act = Act;
    fn layers(&mut self, map: &mut Map<'_>) -> Result<(), String> {
        map.areas("zone", 1);
        Ok(())
    }
    fn event(&mut self, _: Event<Act>, _: &mut Cx<'_>) {}
    fn frame(&mut self, cx: &mut Cx<'_>, _: f32) {
        let red = shown(0xff0000, 1.0);
        let zone = Area::circle(self.0, self.1, 2500.0, red, red);
        cx.feed("zone", Feed::Areas(Arc::new(vec![zone])));
    }
    fn draw(&mut self, _: &mut Ui<Act>, _: &Now) {}
}

#[test]
fn the_globe_hides_what_is_behind_it() {
    let red = |lat: f64, lon: f64| {
        let setup = Setup {
            view: Side::new(Projection::Globe, 10.0, 20.0),
            ..Setup::new("test", "Test")
        };
        let pixels = picture(setup, Zone(lat, lon), 3, "zone")?;
        let red = |p: &&[u8; 4]| p[0] > 120 && p[1] < 60 && p[2] < 60;
        Some(pixels.iter().filter(red).count())
    };
    let (Some(near), Some(far)) = (red(10.0, 20.0), red(-10.0, -160.0)) else {
        return;
    };
    assert!(near > 3000, "{near} red pixels on the near side");
    assert_eq!(far, 0, "red pixels through the globe");
}
