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

pub const DEMOS: [Demo; 49] = [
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
        screen: engine::screen::<culture::pysanka::Pysanka>,
        run: engine::run_args::<culture::pysanka::Pysanka>,
        smoke: engine::smoke::smoke::<culture::pysanka::Pysanka>,
        thumb: include_bytes!("../assets/pysanka.png"),
    },
    Demo {
        key: "rushnyk",
        title: "RUSHNYK",
        pitch: "THREAD AND LOOM: CARPATHIAN CROSS-STITCH AND WEAVING",
        length: "3:12",
        screen: engine::screen::<culture::rushnyk::Rushnyk>,
        run: engine::run_args::<culture::rushnyk::Rushnyk>,
        smoke: engine::smoke::smoke::<culture::rushnyk::Rushnyk>,
        thumb: include_bytes!("../assets/rushnyk.png"),
    },
    Demo {
        key: "tserkva",
        title: "TSERKVA",
        pitch: "TIMBER AND GOLD: WOODEN CHURCHES OF THE CARPATHIANS",
        length: "3:20",
        screen: engine::screen::<culture::tserkva::Tserkva>,
        run: engine::run_args::<culture::tserkva::Tserkva>,
        smoke: engine::smoke::smoke::<culture::tserkva::Tserkva>,
        thumb: include_bytes!("../assets/tserkva.png"),
    },
    Demo {
        key: "futhark",
        title: "FUTHARK",
        pitch: "PATH-TRACED BASALT: THE TWENTY-FOUR ELDER RUNES",
        length: "3:20",
        screen: engine::screen::<culture::futhark::Futhark>,
        run: engine::run_args::<culture::futhark::Futhark>,
        smoke: engine::smoke::smoke::<culture::futhark::Futhark>,
        thumb: include_bytes!("../assets/futhark.png"),
    },
    Demo {
        key: "galdr",
        title: "GALDR",
        pitch: "PATH-TRACED RUNIC STAVES AND BIFROST CAUSTICS",
        length: "3:20",
        screen: engine::screen::<culture::galdr::Galdr>,
        run: engine::run_args::<culture::galdr::Galdr>,
        smoke: engine::smoke::smoke::<culture::galdr::Galdr>,
        thumb: include_bytes!("../assets/galdr.png"),
    },
    Demo {
        key: "sri-yantra",
        title: "SRI YANTRA",
        pitch: "NINE INTERLOCKING TRIANGLES IN BRONZE, GOLD AND LOTUS PETALS",
        length: "2:51",
        screen: engine::screen::<culture::sanskrit::SriYantra>,
        run: engine::run_args::<culture::sanskrit::SriYantra>,
        smoke: engine::smoke::smoke::<culture::sanskrit::SriYantra>,
        thumb: include_bytes!("../assets/thumb-sri-yantra.png"),
    },
    Demo {
        key: "akshara",
        title: "AKSHARA",
        pitch: "DEVANAGARI CALLIGRAPHY FROM PALM LEAF TO FIRELIT SANDSTONE",
        length: "2:37",
        screen: engine::screen::<culture::sanskrit::Akshara>,
        run: engine::run_args::<culture::sanskrit::Akshara>,
        smoke: engine::smoke::smoke::<culture::sanskrit::Akshara>,
        thumb: include_bytes!("../assets/thumb-akshara.png"),
    },
    Demo {
        key: "nakshatra",
        title: "NAKSHATRA",
        pitch: "TWENTY-SEVEN LUNAR MANSIONS ON A SIDDHANTIC BRASS ARMILLARY",
        length: "3:09",
        screen: engine::screen::<culture::sanskrit::Nakshatra>,
        run: engine::run_args::<culture::sanskrit::Nakshatra>,
        smoke: engine::smoke::smoke::<culture::sanskrit::Nakshatra>,
        thumb: include_bytes!("../assets/thumb-nakshatra.png"),
    },
    Demo {
        key: "lapidaria",
        title: "LAPIDARIA",
        pitch: "TRAJAN V-CUT ROMAN CAPITALS CHISELLED IN CARRARA MARBLE",
        length: "2:51",
        screen: engine::screen::<culture::latin::Lapidaria>,
        run: engine::run_args::<culture::latin::Lapidaria>,
        smoke: engine::smoke::smoke::<culture::latin::Lapidaria>,
        thumb: include_bytes!("../assets/thumb-lapidaria.png"),
    },
    Demo {
        key: "tessera",
        title: "TESSERA",
        pitch: "POMPEIIAN OPUS TESSELLATUM GUILLOCHE AND COMPASS MOSAIC",
        length: "2:34",
        screen: engine::screen::<culture::latin::Tessera>,
        run: engine::run_args::<culture::latin::Tessera>,
        smoke: engine::smoke::smoke::<culture::latin::Tessera>,
        thumb: include_bytes!("../assets/thumb-tessera.png"),
    },
    Demo {
        key: "oculus",
        title: "OCULUS",
        pitch: "THE PANTHEON COFFERED DOME UNDER A SWEEPING ROMAN SUNBEAM",
        length: "3:10",
        screen: engine::screen::<culture::latin::Oculus>,
        run: engine::run_args::<culture::latin::Oculus>,
        smoke: engine::smoke::smoke::<culture::latin::Oculus>,
        thumb: include_bytes!("../assets/thumb-oculus.png"),
    },
    Demo {
        key: "meander",
        title: "MEANDER",
        pitch: "ATTIC RED-FIGURE AMPHORAE, GREEK KEY FRIEZES AND PALMETTES",
        length: "3:00",
        screen: engine::screen::<culture::greek::Meander>,
        run: engine::run_args::<culture::greek::Meander>,
        smoke: engine::smoke::smoke::<culture::greek::Meander>,
        thumb: include_bytes!("../assets/thumb-meander.png"),
    },
    Demo {
        key: "antikythera",
        title: "ANTIKYTHERA",
        pitch: "BRONZE ASTRONOMICAL GEAR TRAINS ON METONIC AND SAROS RATIOS",
        length: "3:00",
        screen: engine::screen::<culture::greek::Antikythera>,
        run: engine::run_args::<culture::greek::Antikythera>,
        smoke: engine::smoke::smoke::<culture::greek::Antikythera>,
        thumb: include_bytes!("../assets/thumb-antikythera.png"),
    },
    Demo {
        key: "parthenon",
        title: "ACROPOLIS",
        pitch: "DORIC PENTELIC MARBLE COLONNADE FROM AEGEAN DAWN TO STARS",
        length: "3:00",
        screen: engine::screen::<culture::greek::Parthenon>,
        run: engine::run_args::<culture::greek::Parthenon>,
        smoke: engine::smoke::smoke::<culture::greek::Parthenon>,
        thumb: include_bytes!("../assets/thumb-parthenon.png"),
    },
    Demo {
        key: "cuneiform",
        title: "CUNEIFORM",
        pitch: "WET EUPHRATES CLAY IMPRESSED WITH REED STYLUS WEDGE SIGNS",
        length: "2:49",
        screen: engine::screen::<culture::sumerian::Cuneiform>,
        run: engine::run_args::<culture::sumerian::Cuneiform>,
        smoke: engine::smoke::smoke::<culture::sumerian::Cuneiform>,
        thumb: include_bytes!("../assets/thumb-cuneiform.png"),
    },
    Demo {
        key: "ziggurat",
        title: "ZIGGURAT",
        pitch: "THE GREAT ZIGGURAT OF UR UNDER CRESCENT MOON AND BRAZIERS",
        length: "2:49",
        screen: engine::screen::<culture::sumerian::Ziggurat>,
        run: engine::run_args::<culture::sumerian::Ziggurat>,
        smoke: engine::smoke::smoke::<culture::sumerian::Ziggurat>,
        thumb: include_bytes!("../assets/thumb-ziggurat.png"),
    },
    Demo {
        key: "uruk-seal",
        title: "URUK SEAL",
        pitch: "LAPIS AND CARNELIAN CYLINDER SEAL STAMPING SACRED FRIEZES",
        length: "2:49",
        screen: engine::screen::<culture::sumerian::UrukSeal>,
        run: engine::run_args::<culture::sumerian::UrukSeal>,
        smoke: engine::smoke::smoke::<culture::sumerian::UrukSeal>,
        thumb: include_bytes!("../assets/thumb-uruk-seal.png"),
    },
    Demo {
        key: "stele",
        title: "HAMMURABI",
        pitch: "BLACK DIORITE STELE OF LEGAL COLUMNS AND SOLAR CROWN",
        length: "3:05",
        screen: engine::screen::<culture::akkadian::Stele>,
        run: engine::run_args::<culture::akkadian::Stele>,
        smoke: engine::smoke::smoke::<culture::akkadian::Stele>,
        thumb: include_bytes!("../assets/thumb-stele.png"),
    },
    Demo {
        key: "ishtar",
        title: "ISHTAR GATE",
        pitch: "GLAZED COBALT-LAPIS BRICK RELIEFS ALONG THE PROCESSIONAL WAY",
        length: "2:33",
        screen: engine::screen::<culture::akkadian::Ishtar>,
        run: engine::run_args::<culture::akkadian::Ishtar>,
        smoke: engine::smoke::smoke::<culture::akkadian::Ishtar>,
        thumb: include_bytes!("../assets/thumb-ishtar.png"),
    },
    Demo {
        key: "mulapin",
        title: "MUL.APIN",
        pitch: "BABYLONIAN CLAY PLANISPHERE OF ENLIL, ANU AND EA",
        length: "2:53",
        screen: engine::screen::<culture::akkadian::MulApin>,
        run: engine::run_args::<culture::akkadian::MulApin>,
        smoke: engine::smoke::smoke::<culture::akkadian::MulApin>,
        thumb: include_bytes!("../assets/thumb-mulapin.png"),
    },
    Demo {
        key: "cartouche",
        title: "CARTOUCHE",
        pitch: "SUNKEN-RELIEF ROYAL HIEROGLYPHS IN GOLD, LAPIS AND FAIENCE",
        length: "2:36",
        screen: engine::screen::<culture::egyptian::Cartouche>,
        run: engine::run_args::<culture::egyptian::Cartouche>,
        smoke: engine::smoke::smoke::<culture::egyptian::Cartouche>,
        thumb: include_bytes!("../assets/thumb-cartouche.png"),
    },
    Demo {
        key: "karnak",
        title: "KARNAK",
        pitch: "THE GREAT HYPOSTYLE HALL AND VOLUMETRIC DESERT LIGHT SHAFTS",
        length: "2:49",
        screen: engine::screen::<culture::egyptian::Karnak>,
        run: engine::run_args::<culture::egyptian::Karnak>,
        smoke: engine::smoke::smoke::<culture::egyptian::Karnak>,
        thumb: include_bytes!("../assets/thumb-karnak.png"),
    },
    Demo {
        key: "duat",
        title: "DUAT",
        pitch: "TWELVE HOURS OF THE NIGHT: SOLAR BARQUE ON THE OBSIDIAN NILE",
        length: "3:06",
        screen: engine::screen::<culture::egyptian::Duat>,
        run: engine::run_args::<culture::egyptian::Duat>,
        smoke: engine::smoke::smoke::<culture::egyptian::Duat>,
        thumb: include_bytes!("../assets/thumb-duat.png"),
    },
    Demo {
        key: "knotwork",
        title: "KELLS KNOT",
        pitch: "INSULAR ILLUMINATED OVER-UNDER KNOTWORK AND TRIPLE SPIRALS",
        length: "2:51",
        screen: engine::screen::<culture::celtic::Knotwork>,
        run: engine::run_args::<culture::celtic::Knotwork>,
        smoke: engine::smoke::smoke::<culture::celtic::Knotwork>,
        thumb: include_bytes!("../assets/thumb-knotwork.png"),
    },
    Demo {
        key: "ogham",
        title: "OGHAM",
        pitch: "MOSSY GRANITE STANDING STONES NOTCHED WITH OGHAM STROKES",
        length: "2:48",
        screen: engine::screen::<culture::celtic::Ogham>,
        run: engine::run_args::<culture::celtic::Ogham>,
        smoke: engine::smoke::smoke::<culture::celtic::Ogham>,
        thumb: include_bytes!("../assets/thumb-ogham.png"),
    },
    Demo {
        key: "newgrange",
        title: "NEWGRANGE",
        pitch: "WINTER SOLSTICE PASSAGE TOMB LIT BY THE DAWN ROOF-BOX BEAM",
        length: "2:58",
        screen: engine::screen::<culture::celtic::Newgrange>,
        run: engine::run_args::<culture::celtic::Newgrange>,
        smoke: engine::smoke::smoke::<culture::celtic::Newgrange>,
        thumb: include_bytes!("../assets/thumb-newgrange.png"),
    },
    Demo {
        key: "shanshui",
        title: "SHAN SHUI",
        pitch: "SONG DYNASTY INK-WASH KARST PEAKS, MIST AND CINNABAR SEALS",
        length: "3:00",
        screen: engine::screen::<culture::chinese::ShanShui>,
        run: engine::run_args::<culture::chinese::ShanShui>,
        smoke: engine::smoke::smoke::<culture::chinese::ShanShui>,
        thumb: include_bytes!("../assets/thumb-shanshui.png"),
    },
    Demo {
        key: "oracle",
        title: "ORACLE BONE",
        pitch: "SHANG RITUAL BRONZE DING AND HEAT-CRACKED ORACLE PICTOGRAPHS",
        length: "3:09",
        screen: engine::screen::<culture::chinese::Oracle>,
        run: engine::run_args::<culture::chinese::Oracle>,
        smoke: engine::smoke::smoke::<culture::chinese::Oracle>,
        thumb: include_bytes!("../assets/thumb-oracle.png"),
    },
    Demo {
        key: "dougong",
        title: "DOUGONG",
        pitch: "NAIL-LESS CRIMSON AND GILDED PAGODA BRACKETS AT LANTERN DUSK",
        length: "2:37",
        screen: engine::screen::<culture::chinese::Dougong>,
        run: engine::run_args::<culture::chinese::Dougong>,
        smoke: engine::smoke::smoke::<culture::chinese::Dougong>,
        thumb: include_bytes!("../assets/thumb-dougong.png"),
    },
    Demo {
        key: "kintsugi",
        title: "KINTSUGI",
        pitch: "MATTE BLACK RAKU BOWL MENDED WITH FLOWING 24K GOLD URUSHI",
        length: "3:08",
        screen: engine::screen::<culture::japanese::Kintsugi>,
        run: engine::run_args::<culture::japanese::Kintsugi>,
        smoke: engine::smoke::smoke::<culture::japanese::Kintsugi>,
        thumb: include_bytes!("../assets/thumb-kintsugi.png"),
    },
    Demo {
        key: "kumiko",
        title: "KUMIKO",
        pitch: "ASANOHA AND SEIGAIHA CEDAR LATTICEWORK OVER BACKLIT WASHI",
        length: "2:51",
        screen: engine::screen::<culture::japanese::Kumiko>,
        run: engine::run_args::<culture::japanese::Kumiko>,
        smoke: engine::smoke::smoke::<culture::japanese::Kumiko>,
        thumb: include_bytes!("../assets/thumb-kumiko.png"),
    },
    Demo {
        key: "ukiyo",
        title: "UKIYO",
        pitch: "PRUSSIAN-BLUE WOODBLOCK WAVES, MOUNT FUJI AND SAKURA PETALS",
        length: "2:38",
        screen: engine::screen::<culture::japanese::Ukiyo>,
        run: engine::run_args::<culture::japanese::Ukiyo>,
        smoke: engine::smoke::smoke::<culture::japanese::Ukiyo>,
        thumb: include_bytes!("../assets/thumb-ukiyo.png"),
    },
    Demo {
        key: "petroglyph",
        title: "SUN DAGGER",
        pitch: "CHACO CANYON SOLSTICE SPIRAL PETROGLYPHS AND SANDSTONE SLABS",
        length: "3:08",
        screen: engine::screen::<culture::native::Petroglyph>,
        run: engine::run_args::<culture::native::Petroglyph>,
        smoke: engine::smoke::smoke::<culture::native::Petroglyph>,
        thumb: include_bytes!("../assets/thumb-petroglyph.png"),
    },
    Demo {
        key: "wampum",
        title: "WAMPUM",
        pitch: "HAUDENOSAUNEE QUAHOG SHELL BEADWORK AND TREATY BELT MOTIFS",
        length: "2:34",
        screen: engine::screen::<culture::native::Wampum>,
        run: engine::run_args::<culture::native::Wampum>,
        smoke: engine::smoke::smoke::<culture::native::Wampum>,
        thumb: include_bytes!("../assets/thumb-wampum.png"),
    },
    Demo {
        key: "formline",
        title: "FORMLINE",
        pitch: "CARVED PACIFIC NORTHWEST RED CEDAR OVOIDS IN FIRELIGHT",
        length: "2:47",
        screen: engine::screen::<culture::native::Formline>,
        run: engine::run_args::<culture::native::Formline>,
        smoke: engine::smoke::smoke::<culture::native::Formline>,
        thumb: include_bytes!("../assets/thumb-formline.png"),
    },
    Demo {
        key: "solstice",
        title: "SOLSTICE",
        pitch: "PATH-TRACED SANCTUARY: OGHAM, NEWGRANGE, SHAN SHUI, KINTSUGI, GALDR, FUTHARK & TSERKVA",
        length: "3:20",
        screen: engine::screen::<culture::solstice::Solstice>,
        run: engine::run_args::<culture::solstice::Solstice>,
        smoke: engine::smoke::smoke::<culture::solstice::Solstice>,
        thumb: include_bytes!("../assets/thumb-solstice.png"),
    },
];

fn usage() {
    println!(
        "demos                  open the menu\n\
         demos smoke NAME       render one screen headless and check it (--list names them)\n\
         demos NAME [ARGS...]   play one demo (49 worlds; `demos smoke --list` prints all names);\n\
                                ARGS go to the demo (try `demos meridian --help`)\n\n\
         menu keys: arrows or 1-9 choose, pgup/pgdn or [/] page, enter play, a play all, f fullscreen, esc quit\n\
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registry_has_49_unique_demos_with_valid_thumbs() {
        assert_eq!(DEMOS.len(), 49);
        let mut keys = HashSet::new();
        for d in &DEMOS {
            assert!(keys.insert(d.key), "duplicate demo key {}", d.key);
            assert!(!d.title.is_empty(), "empty title for {}", d.key);
            assert!(!d.pitch.is_empty(), "empty pitch for {}", d.key);
            assert!(
                d.thumb.len() >= 24 && d.thumb.starts_with(b"\x89PNG\r\n\x1a\n"),
                "invalid PNG header for {}",
                d.key
            );
            let w = u32::from_be_bytes([d.thumb[16], d.thumb[17], d.thumb[18], d.thumb[19]]);
            let h = u32::from_be_bytes([d.thumb[20], d.thumb[21], d.thumb[22], d.thumb[23]]);
            assert_eq!((w, h), (640, 400), "bad thumbnail dimensions for {}", d.key);
        }
    }
}
