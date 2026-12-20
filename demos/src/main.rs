//! One binary for the demos, in one window. With no arguments it opens the
//! menu, and each demo plays in the same window, on the same GPU device and
//! music output, and is dropped when it ends; `demos NAME [ARGS...]` plays
//! one directly, with that demo's own command line.

mod atlas;
mod journey;
mod menu;

use engine::shell::{Ctx, Screen};

/// The length of a demo that is an app (it runs until left, so "play all"
/// skips it).
pub const LIVE: &str = "LIVE";

pub struct Demo {
    pub key: &'static str,
    pub title: &'static str,
    pub pitch: &'static str,
    pub length: &'static str,
    /// The demo as a screen of the menu's window.
    pub screen: fn(&mut Ctx, engine::Play) -> Box<dyn Screen>,
    /// The demo on its own, with its own command line.
    pub run: fn(std::vec::IntoIter<String>),
    /// The demo rendered headless once per scene (`demos smoke NAME`).
    pub smoke: fn([u32; 2]) -> Result<Vec<String>, String>,
    pub thumb: &'static [u8],
}

pub const DEMOS: [Demo; 18] = [
    Demo {
        key: "skywatch",
        title: "SKYWATCH",
        pitch: "LIVE AIRCRAFT, WEATHER AND THE SKY OVER SAN DIEGO",
        length: LIVE,
        screen: skywatch::screen,
        run: |args| skywatch::run(args),
        smoke: engine::smoke::smoke::<skywatch::Tour>,
        thumb: include_bytes!("../assets/skywatch.png"),
    },
    Demo {
        key: "meridian",
        title: "MERIDIAN",
        pitch: "THE EARTH FROM ABOVE / EVERY MAP IS A LIE",
        length: "3:08",
        screen: engine::screen::<mapdemo::Meridian>,
        run: engine::run_args::<mapdemo::Meridian>,
        smoke: engine::smoke::smoke::<mapdemo::Meridian>,
        thumb: include_bytes!("../assets/meridian.png"),
    },
    Demo {
        key: "abyss",
        title: "ABYSS",
        pitch: "FROM THE SURFACE TO CHALLENGER DEEP",
        length: "3:28",
        screen: engine::screen::<abyss::Abyss>,
        run: engine::run_args::<abyss::Abyss>,
        smoke: engine::smoke::smoke::<abyss::Abyss>,
        thumb: include_bytes!("../assets/abyss.png"),
    },
    Demo {
        key: "ephemeris",
        title: "EPHEMERIS",
        pitch: "THE NIGHT SKY, COMPUTED",
        length: "3:56",
        screen: engine::screen::<ephemeris::Ephemeris>,
        run: engine::run_args::<ephemeris::Ephemeris>,
        smoke: engine::smoke::smoke::<ephemeris::Ephemeris>,
        thumb: include_bytes!("../assets/ephemeris.png"),
    },
    Demo {
        key: "metropolis",
        title: "METROPOLIS",
        pitch: "FOUR CITIES FROM OPENSTREETMAP, ALIVE FOR A DAY",
        length: "3:37",
        screen: engine::screen::<metropolis::Metropolis>,
        run: engine::run_args::<metropolis::Metropolis>,
        smoke: engine::smoke::smoke::<metropolis::Metropolis>,
        thumb: include_bytes!("../assets/metropolis.png"),
    },
    Demo {
        key: "deeptime",
        title: "DEEP TIME",
        pitch: "PANGAEA TO TOMORROW: 250 MILLION YEARS ON ONE PLANET",
        length: "3:40",
        screen: engine::screen::<deeptime::DeepTime>,
        run: engine::run_args::<deeptime::DeepTime>,
        smoke: engine::smoke::smoke::<deeptime::DeepTime>,
        thumb: include_bytes!("../assets/deeptime.png"),
    },
    Demo {
        key: "inside",
        title: "INSIDE",
        pitch: "DOWN THROUGH THE EARTH TO THE CORE, AND OUT ALONG THE FIELD",
        length: "3:55",
        screen: engine::screen::<inside::Inside>,
        run: engine::run_args::<inside::Inside>,
        smoke: engine::smoke::smoke::<inside::Inside>,
        thumb: include_bytes!("../assets/inside.png"),
    },
    Demo {
        key: "live",
        title: "LIVE",
        pitch: "THE PLANET RIGHT NOW, FROM LIVE FEEDS",
        length: "3:32",
        screen: engine::screen::<live::Live>,
        run: engine::run_args::<live::Live>,
        smoke: engine::smoke::smoke::<live::Live>,
        thumb: include_bytes!("../assets/live.png"),
    },
    Demo {
        key: "watershed",
        title: "WATERSHED",
        pitch: "WHERE EVERY RAINDROP GOES: EVERY RIVER ON EARTH",
        length: "3:50",
        screen: engine::screen::<watershed::Watershed>,
        run: engine::run_args::<watershed::Watershed>,
        smoke: engine::smoke::smoke::<watershed::Watershed>,
        thumb: include_bytes!("../assets/watershed.png"),
    },
    Demo {
        key: "voyagers",
        title: "VOYAGERS",
        pitch: "HOW WE LEFT HOME: CANOES TO THE VOYAGER PROBES",
        length: "3:52",
        screen: engine::screen::<voyagers::Voyagers>,
        run: engine::run_args::<voyagers::Voyagers>,
        smoke: engine::smoke::smoke::<voyagers::Voyagers>,
        thumb: include_bytes!("../assets/voyagers.png"),
    },
    Demo {
        key: "signal",
        title: "SIGNAL",
        pitch: "THE HIDDEN WIRING OF THE WORLD: CABLES, SATELLITES, ONE PACKET",
        length: "3:28",
        screen: engine::screen::<signal::Signal>,
        run: engine::run_args::<signal::Signal>,
        smoke: engine::smoke::smoke::<signal::Signal>,
        thumb: include_bytes!("../assets/signal.png"),
    },
    Demo {
        key: "weather",
        title: "WEATHER",
        pitch: "ONE REAL WEEK OF THE ATMOSPHERE, AND HURRICANE IAN",
        length: "3:38",
        screen: engine::screen::<weather::Weather>,
        run: engine::run_args::<weather::Weather>,
        smoke: engine::smoke::smoke::<weather::Weather>,
        thumb: include_bytes!("../assets/weather.png"),
    },
    Demo {
        key: "journey",
        title: "JOURNEY",
        pitch: "FROM THE MOON TO UNDER THE SEA, THROUGH THE DEMOS",
        length: "1:10",
        screen: engine::screen::<journey::Journey>,
        run: engine::run_args::<journey::Journey>,
        smoke: engine::smoke::smoke::<journey::Journey>,
        thumb: include_bytes!("../assets/journey.png"),
    },
    Demo {
        key: "pysanka",
        title: "PYSANKA",
        pitch: "WAX AND DYE: CARPATHIAN EGG ORNAMENTATION",
        length: "3:12",
        screen: engine::screen::<pysanka::Pysanka>,
        run: engine::run_args::<pysanka::Pysanka>,
        smoke: engine::smoke::smoke::<pysanka::Pysanka>,
        thumb: include_bytes!("../assets/pysanka.png"),
    },
    Demo {
        key: "rushnyk",
        title: "RUSHNYK",
        pitch: "THREAD AND LOOM: CARPATHIAN CROSS-STITCH AND WEAVING",
        length: "3:12",
        screen: engine::screen::<rushnyk::Rushnyk>,
        run: engine::run_args::<rushnyk::Rushnyk>,
        smoke: engine::smoke::smoke::<rushnyk::Rushnyk>,
        thumb: include_bytes!("../assets/rushnyk.png"),
    },
    Demo {
        key: "tserkva",
        title: "TSERKVA",
        pitch: "TIMBER AND GOLD: WOODEN CHURCHES OF THE CARPATHIANS",
        length: "3:20",
        screen: engine::screen::<tserkva::Tserkva>,
        run: engine::run_args::<tserkva::Tserkva>,
        smoke: engine::smoke::smoke::<tserkva::Tserkva>,
        thumb: include_bytes!("../assets/tserkva.png"),
    },
    Demo {
        key: "futhark",
        title: "FUTHARK",
        pitch: "PATH-TRACED BASALT: THE TWENTY-FOUR ELDER RUNES",
        length: "3:20",
        screen: engine::screen::<futhark::Futhark>,
        run: engine::run_args::<futhark::Futhark>,
        smoke: engine::smoke::smoke::<futhark::Futhark>,
        thumb: include_bytes!("../assets/futhark.png"),
    },
    Demo {
        key: "galdr",
        title: "GALDR",
        pitch: "PATH-TRACED RUNIC STAVES AND BIFROST CAUSTICS",
        length: "3:20",
        screen: engine::screen::<galdr::Galdr>,
        run: engine::run_args::<galdr::Galdr>,
        smoke: engine::smoke::smoke::<galdr::Galdr>,
        thumb: include_bytes!("../assets/galdr.png"),
    },
];

fn usage() {
    println!(
        "demos                  open the menu\n\
         demos smoke NAME       render one screen headless and check it (--list names them)\n\
         demos NAME [ARGS...]   play one demo (NAME: skywatch, meridian, abyss, ephemeris, metropolis, deeptime, inside, live, watershed, voyagers, signal, weather, journey, pysanka, rushnyk, tserkva, futhark, galdr);\n\
                                ARGS go to the demo (try `demos meridian --help`)\n\n\
         menu keys: arrows or 1-9 choose, enter play, a play all, f fullscreen, esc quit\n\
         in a demo: esc back to the menu, q quit"
    );
}

/// `demos smoke NAME`: renders one screen headless, a frame per scene, and
/// exits 1 on any problem; `demos smoke --list` names the screens. One
/// screen a process, so the launcher's test can't pile them up on one GPU.
fn smoke(name: Option<&str>) {
    let screens = DEMOS.iter().map(|d| (d.key, d.smoke)).chain([(
        "atlas",
        engine::smoke::smoke::<atlas::Atlas> as fn([u32; 2]) -> Result<Vec<String>, String>,
    )]);
    let all: Vec<_> = screens.collect();
    let Some(name) = name else {
        eprintln!("demos smoke: name a screen, or --list");
        std::process::exit(2);
    };
    if name == "--list" {
        for (k, _) in &all {
            println!("{k}");
        }
        return;
    }
    let Some((_, run)) = all.iter().find(|(k, _)| *k == name) else {
        eprintln!("demos smoke: unknown screen {name}");
        std::process::exit(2);
    };
    let problems = run([640, 400]).unwrap_or_else(|e| vec![e]);
    for p in &problems {
        eprintln!("{p}");
    }
    if !problems.is_empty() {
        std::process::exit(1);
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("--fullscreen" | "--mute") => {
            let look = engine::shell::Window0 {
                title: "DEMOS".into(),
                size: [1440.0, 860.0],
                fullscreen: args.iter().any(|a| a == "--fullscreen"),
                mute: args.iter().any(|a| a == "--mute"),
            };
            let first: engine::shell::First =
                Box::new(|cx| Ok(Box::new(menu::Menu::new(cx)?) as Box<dyn Screen>));
            if let Err(e) = engine::shell::run(look, first) {
                eprintln!("demos: {e}");
                std::process::exit(1);
            }
        }
        Some("-h" | "--help") => usage(),
        Some("smoke") => smoke(args.get(1).map(String::as_str)),
        // The engine's geographic layers on a test screen (not in the menu).
        Some("atlas") => engine::run_args::<atlas::Atlas>(args.into_iter().skip(1)),
        Some(name) => {
            let Some(d) = DEMOS.iter().find(|d| d.key == name) else {
                eprintln!("demos: unknown demo {name}");
                usage();
                std::process::exit(2);
            };
            args.remove(0);
            (d.run)(args.into_iter());
        }
    }
}
