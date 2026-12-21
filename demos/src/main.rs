//! One binary for the demos, in one window. With no arguments it opens the
//! menu, and each demo plays in the same window, on the same GPU device and
//! music output, and is dropped when it ends; `demos NAME [ARGS...]` plays
//! one directly, with that demo's own command line.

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

macro_rules! demo {
    ($key:literal, $title:literal, $pitch:literal, $length:expr, $ty:ty, $thumb:expr) => {
        Demo {
            key: $key,
            title: $title,
            pitch: $pitch,
            length: $length,
            screen: engine::screen::<$ty>,
            run: engine::run_args::<$ty>,
            smoke: engine::smoke::smoke::<$ty>,
            thumb: $thumb,
        }
    };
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
    demo!("meridian", "MERIDIAN", "THE EARTH FROM ABOVE / EVERY MAP IS A LIE", "3:08", demos::mapdemo::Meridian, include_bytes!("../assets/meridian.png")),
    demo!("abyss", "ABYSS", "FROM THE SURFACE TO CHALLENGER DEEP", "3:28", demos::abyss::Abyss, include_bytes!("../assets/abyss.png")),
    demo!("ephemeris", "EPHEMERIS", "THE NIGHT SKY, COMPUTED", "3:56", demos::ephemeris::Ephemeris, include_bytes!("../assets/ephemeris.png")),
    demo!("metropolis", "METROPOLIS", "FOUR CITIES FROM OPENSTREETMAP, ALIVE FOR A DAY", "3:37", demos::metropolis::Metropolis, include_bytes!("../assets/metropolis.png")),
    demo!("deeptime", "DEEP TIME", "PANGAEA TO TOMORROW: 250 MILLION YEARS ON ONE PLANET", "3:40", demos::deeptime::DeepTime, include_bytes!("../assets/deeptime.png")),
    demo!("inside", "INSIDE", "DOWN THROUGH THE EARTH TO THE CORE, AND OUT ALONG THE FIELD", "3:55", demos::inside::Inside, include_bytes!("../assets/inside.png")),
    demo!("live", "LIVE", "THE PLANET RIGHT NOW, FROM LIVE FEEDS", "3:32", demos::live::Live, include_bytes!("../assets/live.png")),
    demo!("watershed", "WATERSHED", "WHERE EVERY RAINDROP GOES: EVERY RIVER ON EARTH", "3:50", demos::watershed::Watershed, include_bytes!("../assets/watershed.png")),
    demo!("voyagers", "VOYAGERS", "HOW WE LEFT HOME: CANOES TO THE VOYAGER PROBES", "3:52", demos::voyagers::Voyagers, include_bytes!("../assets/voyagers.png")),
    demo!("signal", "SIGNAL", "THE HIDDEN WIRING OF THE WORLD: CABLES, SATELLITES, ONE PACKET", "3:28", demos::signal::Signal, include_bytes!("../assets/signal.png")),
    demo!("weather", "WEATHER", "ONE REAL WEEK OF THE ATMOSPHERE, AND HURRICANE IAN", "3:38", demos::weather::Weather, include_bytes!("../assets/weather.png")),
    demo!("journey", "JOURNEY", "FROM THE MOON TO UNDER THE SEA, THROUGH THE DEMOS", "1:10", demos::journey::Journey, include_bytes!("../assets/journey.png")),
    demo!("pysanka", "PYSANKA", "WAX AND DYE: CARPATHIAN EGG ORNAMENTATION", "3:12", culture::pysanka::Pysanka, include_bytes!("../assets/pysanka.png")),
    demo!("rushnyk", "RUSHNYK", "THREAD AND LOOM: CARPATHIAN CROSS-STITCH AND WEAVING", "3:12", culture::rushnyk::Rushnyk, include_bytes!("../assets/rushnyk.png")),
    demo!("tserkva", "TSERKVA", "TIMBER AND GOLD: WOODEN CHURCHES OF THE CARPATHIANS", "3:20", culture::tserkva::Tserkva, include_bytes!("../assets/tserkva.png")),
    demo!("futhark", "FUTHARK", "PATH-TRACED BASALT: THE TWENTY-FOUR ELDER RUNES", "3:20", culture::futhark::Futhark, include_bytes!("../assets/futhark.png")),
    demo!("galdr", "GALDR", "PATH-TRACED RUNIC STAVES AND BIFROST CAUSTICS", "3:20", culture::galdr::Galdr, include_bytes!("../assets/galdr.png")),
    demo!("sri-yantra", "SRI YANTRA", "NINE INTERLOCKING TRIANGLES IN BRONZE, GOLD AND LOTUS PETALS", "2:51", culture::sanskrit::SriYantra, include_bytes!("../assets/thumb-sri-yantra.png")),
    demo!("akshara", "AKSHARA", "DEVANAGARI CALLIGRAPHY FROM PALM LEAF TO FIRELIT SANDSTONE", "2:37", culture::sanskrit::Akshara, include_bytes!("../assets/thumb-akshara.png")),
    demo!("nakshatra", "NAKSHATRA", "TWENTY-SEVEN LUNAR MANSIONS ON A SIDDHANTIC BRASS ARMILLARY", "3:09", culture::sanskrit::Nakshatra, include_bytes!("../assets/thumb-nakshatra.png")),
    demo!("lapidaria", "LAPIDARIA", "TRAJAN V-CUT ROMAN CAPITALS CHISELLED IN CARRARA MARBLE", "2:51", culture::latin::Lapidaria, include_bytes!("../assets/thumb-lapidaria.png")),
    demo!("tessera", "TESSERA", "POMPEIIAN OPUS TESSELLATUM GUILLOCHE AND COMPASS MOSAIC", "2:34", culture::latin::Tessera, include_bytes!("../assets/thumb-tessera.png")),
    demo!("oculus", "OCULUS", "THE PANTHEON COFFERED DOME UNDER A SWEEPING ROMAN SUNBEAM", "3:10", culture::latin::Oculus, include_bytes!("../assets/thumb-oculus.png")),
    demo!("meander", "MEANDER", "ATTIC RED-FIGURE AMPHORAE, GREEK KEY FRIEZES AND PALMETTES", "3:00", culture::greek::Meander, include_bytes!("../assets/thumb-meander.png")),
    demo!("antikythera", "ANTIKYTHERA", "BRONZE ASTRONOMICAL GEAR TRAINS ON METONIC AND SAROS RATIOS", "3:00", culture::greek::Antikythera, include_bytes!("../assets/thumb-antikythera.png")),
    demo!("parthenon", "ACROPOLIS", "DORIC PENTELIC MARBLE COLONNADE FROM AEGEAN DAWN TO STARS", "3:00", culture::greek::Parthenon, include_bytes!("../assets/thumb-parthenon.png")),
    demo!("cuneiform", "CUNEIFORM", "WET EUPHRATES CLAY IMPRESSED WITH REED STYLUS WEDGE SIGNS", "2:49", culture::sumerian::Cuneiform, include_bytes!("../assets/thumb-cuneiform.png")),
    demo!("ziggurat", "ZIGGURAT", "THE GREAT ZIGGURAT OF UR UNDER CRESCENT MOON AND BRAZIERS", "2:49", culture::sumerian::Ziggurat, include_bytes!("../assets/thumb-ziggurat.png")),
    demo!("uruk-seal", "URUK SEAL", "LAPIS AND CARNELIAN CYLINDER SEAL STAMPING SACRED FRIEZES", "2:49", culture::sumerian::UrukSeal, include_bytes!("../assets/thumb-uruk-seal.png")),
    demo!("stele", "HAMMURABI", "BLACK DIORITE STELE OF LEGAL COLUMNS AND SOLAR CROWN", "3:05", culture::akkadian::Stele, include_bytes!("../assets/thumb-stele.png")),
    demo!("ishtar", "ISHTAR GATE", "GLAZED COBALT-LAPIS BRICK RELIEFS ALONG THE PROCESSIONAL WAY", "2:33", culture::akkadian::Ishtar, include_bytes!("../assets/thumb-ishtar.png")),
    demo!("mulapin", "MUL.APIN", "BABYLONIAN CLAY PLANISPHERE OF ENLIL, ANU AND EA", "2:53", culture::akkadian::MulApin, include_bytes!("../assets/thumb-mulapin.png")),
    demo!("cartouche", "CARTOUCHE", "SUNKEN-RELIEF ROYAL HIEROGLYPHS IN GOLD, LAPIS AND FAIENCE", "2:36", culture::egyptian::Cartouche, include_bytes!("../assets/thumb-cartouche.png")),
    demo!("karnak", "KARNAK", "THE GREAT HYPOSTYLE HALL AND VOLUMETRIC DESERT LIGHT SHAFTS", "2:49", culture::egyptian::Karnak, include_bytes!("../assets/thumb-karnak.png")),
    demo!("duat", "DUAT", "TWELVE HOURS OF THE NIGHT: SOLAR BARQUE ON THE OBSIDIAN NILE", "3:06", culture::egyptian::Duat, include_bytes!("../assets/thumb-duat.png")),
    demo!("knotwork", "KELLS KNOT", "INSULAR ILLUMINATED OVER-UNDER KNOTWORK AND TRIPLE SPIRALS", "2:51", culture::celtic::Knotwork, include_bytes!("../assets/thumb-knotwork.png")),
    demo!("ogham", "OGHAM", "MOSSY GRANITE STANDING STONES NOTCHED WITH OGHAM STROKES", "2:48", culture::celtic::Ogham, include_bytes!("../assets/thumb-ogham.png")),
    demo!("newgrange", "NEWGRANGE", "WINTER SOLSTICE PASSAGE TOMB LIT BY THE DAWN ROOF-BOX BEAM", "2:58", culture::celtic::Newgrange, include_bytes!("../assets/thumb-newgrange.png")),
    demo!("shanshui", "SHAN SHUI", "SONG DYNASTY INK-WASH KARST PEAKS, MIST AND CINNABAR SEALS", "3:00", culture::chinese::ShanShui, include_bytes!("../assets/thumb-shanshui.png")),
    demo!("oracle", "ORACLE BONE", "SHANG RITUAL BRONZE DING AND HEAT-CRACKED ORACLE PICTOGRAPHS", "3:09", culture::chinese::Oracle, include_bytes!("../assets/thumb-oracle.png")),
    demo!("dougong", "DOUGONG", "NAIL-LESS CRIMSON AND GILDED PAGODA BRACKETS AT LANTERN DUSK", "2:37", culture::chinese::Dougong, include_bytes!("../assets/thumb-dougong.png")),
    demo!("kintsugi", "KINTSUGI", "MATTE BLACK RAKU BOWL MENDED WITH FLOWING 24K GOLD URUSHI", "3:08", culture::japanese::Kintsugi, include_bytes!("../assets/thumb-kintsugi.png")),
    demo!("kumiko", "KUMIKO", "ASANOHA AND SEIGAIHA CEDAR LATTICEWORK OVER BACKLIT WASHI", "2:51", culture::japanese::Kumiko, include_bytes!("../assets/thumb-kumiko.png")),
    demo!("ukiyo", "UKIYO", "PRUSSIAN-BLUE WOODBLOCK WAVES, MOUNT FUJI AND SAKURA PETALS", "2:38", culture::japanese::Ukiyo, include_bytes!("../assets/thumb-ukiyo.png")),
    demo!("petroglyph", "SUN DAGGER", "CHACO CANYON SOLSTICE SPIRAL PETROGLYPHS AND SANDSTONE SLABS", "3:08", culture::native::Petroglyph, include_bytes!("../assets/thumb-petroglyph.png")),
    demo!("wampum", "WAMPUM", "HAUDENOSAUNEE QUAHOG SHELL BEADWORK AND TREATY BELT MOTIFS", "2:34", culture::native::Wampum, include_bytes!("../assets/thumb-wampum.png")),
    demo!("formline", "FORMLINE", "CARVED PACIFIC NORTHWEST RED CEDAR OVOIDS IN FIRELIGHT", "2:47", culture::native::Formline, include_bytes!("../assets/thumb-formline.png")),
    demo!("solstice", "SOLSTICE", "PATH-TRACED SANCTUARY: OGHAM, NEWGRANGE, SHAN SHUI, KINTSUGI, GALDR, FUTHARK & TSERKVA", "3:20", culture::solstice::Solstice, include_bytes!("../assets/thumb-solstice.png")),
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
        engine::smoke::smoke::<demos::atlas::Atlas> as fn([u32; 2]) -> Result<Vec<String>, String>,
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
        Some("atlas") => engine::run_args::<demos::atlas::Atlas>(args.into_iter().skip(1)),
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
