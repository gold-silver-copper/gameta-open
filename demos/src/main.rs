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
    Demo {
        key: "sri-yantra",
        title: "SRI YANTRA",
        pitch: "NINE INTERLOCKING TRIANGLES IN BRONZE, GOLD AND LOTUS PETALS",
        length: "2:51",
        screen: engine::screen::<sanskrit::SriYantra>,
        run: engine::run_args::<sanskrit::SriYantra>,
        smoke: engine::smoke::smoke::<sanskrit::SriYantra>,
        thumb: include_bytes!("../sanskrit/thumbs/thumb-sri-yantra.png"),
    },
    Demo {
        key: "akshara",
        title: "AKSHARA",
        pitch: "DEVANAGARI CALLIGRAPHY FROM PALM LEAF TO FIRELIT SANDSTONE",
        length: "2:37",
        screen: engine::screen::<sanskrit::Akshara>,
        run: engine::run_args::<sanskrit::Akshara>,
        smoke: engine::smoke::smoke::<sanskrit::Akshara>,
        thumb: include_bytes!("../sanskrit/thumbs/thumb-akshara.png"),
    },
    Demo {
        key: "nakshatra",
        title: "NAKSHATRA",
        pitch: "TWENTY-SEVEN LUNAR MANSIONS ON A SIDDHANTIC BRASS ARMILLARY",
        length: "3:09",
        screen: engine::screen::<sanskrit::Nakshatra>,
        run: engine::run_args::<sanskrit::Nakshatra>,
        smoke: engine::smoke::smoke::<sanskrit::Nakshatra>,
        thumb: include_bytes!("../sanskrit/thumbs/thumb-nakshatra.png"),
    },
    Demo {
        key: "lapidaria",
        title: "LAPIDARIA",
        pitch: "TRAJAN V-CUT ROMAN CAPITALS CHISELLED IN CARRARA MARBLE",
        length: "2:51",
        screen: engine::screen::<latin::Lapidaria>,
        run: engine::run_args::<latin::Lapidaria>,
        smoke: engine::smoke::smoke::<latin::Lapidaria>,
        thumb: include_bytes!("../latin/thumbs/thumb-lapidaria.png"),
    },
    Demo {
        key: "tessera",
        title: "TESSERA",
        pitch: "POMPEIIAN OPUS TESSELLATUM GUILLOCHE AND COMPASS MOSAIC",
        length: "2:34",
        screen: engine::screen::<latin::Tessera>,
        run: engine::run_args::<latin::Tessera>,
        smoke: engine::smoke::smoke::<latin::Tessera>,
        thumb: include_bytes!("../latin/thumbs/thumb-tessera.png"),
    },
    Demo {
        key: "oculus",
        title: "OCULUS",
        pitch: "THE PANTHEON COFFERED DOME UNDER A SWEEPING ROMAN SUNBEAM",
        length: "3:10",
        screen: engine::screen::<latin::Oculus>,
        run: engine::run_args::<latin::Oculus>,
        smoke: engine::smoke::smoke::<latin::Oculus>,
        thumb: include_bytes!("../latin/thumbs/thumb-oculus.png"),
    },
    Demo {
        key: "meander",
        title: "MEANDER",
        pitch: "ATTIC RED-FIGURE AMPHORAE, GREEK KEY FRIEZES AND PALMETTES",
        length: "3:00",
        screen: engine::screen::<greek::Meander>,
        run: engine::run_args::<greek::Meander>,
        smoke: engine::smoke::smoke::<greek::Meander>,
        thumb: include_bytes!("../greek/thumbs/thumb-meander.png"),
    },
    Demo {
        key: "antikythera",
        title: "ANTIKYTHERA",
        pitch: "BRONZE ASTRONOMICAL GEAR TRAINS ON METONIC AND SAROS RATIOS",
        length: "3:00",
        screen: engine::screen::<greek::Antikythera>,
        run: engine::run_args::<greek::Antikythera>,
        smoke: engine::smoke::smoke::<greek::Antikythera>,
        thumb: include_bytes!("../greek/thumbs/thumb-antikythera.png"),
    },
    Demo {
        key: "parthenon",
        title: "ACROPOLIS",
        pitch: "DORIC PENTELIC MARBLE COLONNADE FROM AEGEAN DAWN TO STARS",
        length: "3:00",
        screen: engine::screen::<greek::Parthenon>,
        run: engine::run_args::<greek::Parthenon>,
        smoke: engine::smoke::smoke::<greek::Parthenon>,
        thumb: include_bytes!("../greek/thumbs/thumb-parthenon.png"),
    },
    Demo {
        key: "cuneiform",
        title: "CUNEIFORM",
        pitch: "WET EUPHRATES CLAY IMPRESSED WITH REED STYLUS WEDGE SIGNS",
        length: "2:49",
        screen: engine::screen::<sumerian::Cuneiform>,
        run: engine::run_args::<sumerian::Cuneiform>,
        smoke: engine::smoke::smoke::<sumerian::Cuneiform>,
        thumb: include_bytes!("../sumerian/thumbs/thumb-cuneiform.png"),
    },
    Demo {
        key: "ziggurat",
        title: "ZIGGURAT",
        pitch: "THE GREAT ZIGGURAT OF UR UNDER CRESCENT MOON AND BRAZIERS",
        length: "2:49",
        screen: engine::screen::<sumerian::Ziggurat>,
        run: engine::run_args::<sumerian::Ziggurat>,
        smoke: engine::smoke::smoke::<sumerian::Ziggurat>,
        thumb: include_bytes!("../sumerian/thumbs/thumb-ziggurat.png"),
    },
    Demo {
        key: "uruk-seal",
        title: "URUK SEAL",
        pitch: "LAPIS AND CARNELIAN CYLINDER SEAL STAMPING SACRED FRIEZES",
        length: "2:49",
        screen: engine::screen::<sumerian::UrukSeal>,
        run: engine::run_args::<sumerian::UrukSeal>,
        smoke: engine::smoke::smoke::<sumerian::UrukSeal>,
        thumb: include_bytes!("../sumerian/thumbs/thumb-uruk-seal.png"),
    },
    Demo {
        key: "stele",
        title: "HAMMURABI",
        pitch: "BLACK DIORITE STELE OF LEGAL COLUMNS AND SOLAR CROWN",
        length: "3:05",
        screen: engine::screen::<akkadian::Stele>,
        run: engine::run_args::<akkadian::Stele>,
        smoke: engine::smoke::smoke::<akkadian::Stele>,
        thumb: include_bytes!("../akkadian/thumbs/thumb-stele.png"),
    },
    Demo {
        key: "ishtar",
        title: "ISHTAR GATE",
        pitch: "GLAZED COBALT-LAPIS BRICK RELIEFS ALONG THE PROCESSIONAL WAY",
        length: "2:33",
        screen: engine::screen::<akkadian::Ishtar>,
        run: engine::run_args::<akkadian::Ishtar>,
        smoke: engine::smoke::smoke::<akkadian::Ishtar>,
        thumb: include_bytes!("../akkadian/thumbs/thumb-ishtar.png"),
    },
    Demo {
        key: "mulapin",
        title: "MUL.APIN",
        pitch: "BABYLONIAN CLAY PLANISPHERE OF ENLIL, ANU AND EA",
        length: "2:53",
        screen: engine::screen::<akkadian::MulApin>,
        run: engine::run_args::<akkadian::MulApin>,
        smoke: engine::smoke::smoke::<akkadian::MulApin>,
        thumb: include_bytes!("../akkadian/thumbs/thumb-mulapin.png"),
    },
    Demo {
        key: "cartouche",
        title: "CARTOUCHE",
        pitch: "SUNKEN-RELIEF ROYAL HIEROGLYPHS IN GOLD, LAPIS AND FAIENCE",
        length: "2:36",
        screen: engine::screen::<egyptian::Cartouche>,
        run: engine::run_args::<egyptian::Cartouche>,
        smoke: engine::smoke::smoke::<egyptian::Cartouche>,
        thumb: include_bytes!("../egyptian/thumbs/thumb-cartouche.png"),
    },
    Demo {
        key: "karnak",
        title: "KARNAK",
        pitch: "THE GREAT HYPOSTYLE HALL AND VOLUMETRIC DESERT LIGHT SHAFTS",
        length: "2:49",
        screen: engine::screen::<egyptian::Karnak>,
        run: engine::run_args::<egyptian::Karnak>,
        smoke: engine::smoke::smoke::<egyptian::Karnak>,
        thumb: include_bytes!("../egyptian/thumbs/thumb-karnak.png"),
    },
    Demo {
        key: "duat",
        title: "DUAT",
        pitch: "TWELVE HOURS OF THE NIGHT: SOLAR BARQUE ON THE OBSIDIAN NILE",
        length: "3:06",
        screen: engine::screen::<egyptian::Duat>,
        run: engine::run_args::<egyptian::Duat>,
        smoke: engine::smoke::smoke::<egyptian::Duat>,
        thumb: include_bytes!("../egyptian/thumbs/thumb-duat.png"),
    },
    Demo {
        key: "knotwork",
        title: "KELLS KNOT",
        pitch: "INSULAR ILLUMINATED OVER-UNDER KNOTWORK AND TRIPLE SPIRALS",
        length: "2:51",
        screen: engine::screen::<celtic::Knotwork>,
        run: engine::run_args::<celtic::Knotwork>,
        smoke: engine::smoke::smoke::<celtic::Knotwork>,
        thumb: include_bytes!("../celtic/thumbs/thumb-knotwork.png"),
    },
    Demo {
        key: "ogham",
        title: "OGHAM",
        pitch: "MOSSY GRANITE STANDING STONES NOTCHED WITH OGHAM STROKES",
        length: "2:48",
        screen: engine::screen::<celtic::Ogham>,
        run: engine::run_args::<celtic::Ogham>,
        smoke: engine::smoke::smoke::<celtic::Ogham>,
        thumb: include_bytes!("../celtic/thumbs/thumb-ogham.png"),
    },
    Demo {
        key: "newgrange",
        title: "NEWGRANGE",
        pitch: "WINTER SOLSTICE PASSAGE TOMB LIT BY THE DAWN ROOF-BOX BEAM",
        length: "2:58",
        screen: engine::screen::<celtic::Newgrange>,
        run: engine::run_args::<celtic::Newgrange>,
        smoke: engine::smoke::smoke::<celtic::Newgrange>,
        thumb: include_bytes!("../celtic/thumbs/thumb-newgrange.png"),
    },
    Demo {
        key: "shanshui",
        title: "SHAN SHUI",
        pitch: "SONG DYNASTY INK-WASH KARST PEAKS, MIST AND CINNABAR SEALS",
        length: "3:00",
        screen: engine::screen::<chinese::ShanShui>,
        run: engine::run_args::<chinese::ShanShui>,
        smoke: engine::smoke::smoke::<chinese::ShanShui>,
        thumb: include_bytes!("../chinese/thumbs/thumb-shanshui.png"),
    },
    Demo {
        key: "oracle",
        title: "ORACLE BONE",
        pitch: "SHANG RITUAL BRONZE DING AND HEAT-CRACKED ORACLE PICTOGRAPHS",
        length: "3:09",
        screen: engine::screen::<chinese::Oracle>,
        run: engine::run_args::<chinese::Oracle>,
        smoke: engine::smoke::smoke::<chinese::Oracle>,
        thumb: include_bytes!("../chinese/thumbs/thumb-oracle.png"),
    },
    Demo {
        key: "dougong",
        title: "DOUGONG",
        pitch: "NAIL-LESS CRIMSON AND GILDED PAGODA BRACKETS AT LANTERN DUSK",
        length: "2:37",
        screen: engine::screen::<chinese::Dougong>,
        run: engine::run_args::<chinese::Dougong>,
        smoke: engine::smoke::smoke::<chinese::Dougong>,
        thumb: include_bytes!("../chinese/thumbs/thumb-dougong.png"),
    },
    Demo {
        key: "kintsugi",
        title: "KINTSUGI",
        pitch: "MATTE BLACK RAKU BOWL MENDED WITH FLOWING 24K GOLD URUSHI",
        length: "3:08",
        screen: engine::screen::<japanese::Kintsugi>,
        run: engine::run_args::<japanese::Kintsugi>,
        smoke: engine::smoke::smoke::<japanese::Kintsugi>,
        thumb: include_bytes!("../japanese/thumbs/thumb-kintsugi.png"),
    },
    Demo {
        key: "kumiko",
        title: "KUMIKO",
        pitch: "ASANOHA AND SEIGAIHA CEDAR LATTICEWORK OVER BACKLIT WASHI",
        length: "2:51",
        screen: engine::screen::<japanese::Kumiko>,
        run: engine::run_args::<japanese::Kumiko>,
        smoke: engine::smoke::smoke::<japanese::Kumiko>,
        thumb: include_bytes!("../japanese/thumbs/thumb-kumiko.png"),
    },
    Demo {
        key: "ukiyo",
        title: "UKIYO",
        pitch: "PRUSSIAN-BLUE WOODBLOCK WAVES, MOUNT FUJI AND SAKURA PETALS",
        length: "2:38",
        screen: engine::screen::<japanese::Ukiyo>,
        run: engine::run_args::<japanese::Ukiyo>,
        smoke: engine::smoke::smoke::<japanese::Ukiyo>,
        thumb: include_bytes!("../japanese/thumbs/thumb-ukiyo.png"),
    },
    Demo {
        key: "petroglyph",
        title: "SUN DAGGER",
        pitch: "CHACO CANYON SOLSTICE SPIRAL PETROGLYPHS AND SANDSTONE SLABS",
        length: "3:08",
        screen: engine::screen::<native::Petroglyph>,
        run: engine::run_args::<native::Petroglyph>,
        smoke: engine::smoke::smoke::<native::Petroglyph>,
        thumb: include_bytes!("../native/thumbs/thumb-petroglyph.png"),
    },
    Demo {
        key: "wampum",
        title: "WAMPUM",
        pitch: "HAUDENOSAUNEE QUAHOG SHELL BEADWORK AND TREATY BELT MOTIFS",
        length: "2:34",
        screen: engine::screen::<native::Wampum>,
        run: engine::run_args::<native::Wampum>,
        smoke: engine::smoke::smoke::<native::Wampum>,
        thumb: include_bytes!("../native/thumbs/thumb-wampum.png"),
    },
    Demo {
        key: "formline",
        title: "FORMLINE",
        pitch: "CARVED PACIFIC NORTHWEST RED CEDAR OVOIDS IN FIRELIGHT",
        length: "2:47",
        screen: engine::screen::<native::Formline>,
        run: engine::run_args::<native::Formline>,
        smoke: engine::smoke::smoke::<native::Formline>,
        thumb: include_bytes!("../native/thumbs/thumb-formline.png"),
    },
    Demo {
        key: "solstice",
        title: "SOLSTICE",
        pitch: "PATH-TRACED SANCTUARY: OGHAM, NEWGRANGE, SHAN SHUI, KINTSUGI, GALDR, FUTHARK & TSERKVA",
        length: "3:20",
        screen: engine::screen::<solstice::Solstice>,
        run: engine::run_args::<solstice::Solstice>,
        smoke: engine::smoke::smoke::<solstice::Solstice>,
        thumb: include_bytes!("../solstice/thumbs/thumb-solstice.png"),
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
