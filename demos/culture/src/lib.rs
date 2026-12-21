//! Unified raymarched, relief, and path-traced culture studies.
//!
//! Consolidates 16 formerly separate culture crates (36 pieces) onto shared
//! fullscreen-plate (`plate`) and temporal path-tracer (`pathtrace`) runtimes.

pub mod pathtrace;
pub mod plate;

pub mod akkadian;
pub mod celtic;
pub mod chinese;
pub mod egyptian;
pub mod futhark;
pub mod galdr;
pub mod greek;
pub mod japanese;
pub mod latin;
pub mod native;
pub mod pysanka;
pub mod rushnyk;
pub mod sanskrit;
pub mod solstice;
pub mod sumerian;
pub mod tserkva;

/// Named piece entry for the standalone `culture` runner.
pub struct Piece {
    pub key: &'static str,
    pub run: fn(std::vec::IntoIter<String>),
}

macro_rules! piece {
    ($key:literal, $ty:ty) => {
        Piece {
            key: $key,
            run: engine::run_args::<$ty>,
        }
    };
}

/// All 36 cultural studies in this crate.
pub const PIECES: [Piece; 36] = [
    piece!("pysanka", pysanka::Pysanka),
    piece!("rushnyk", rushnyk::Rushnyk),
    piece!("tserkva", tserkva::Tserkva),
    piece!("futhark", futhark::Futhark),
    piece!("galdr", galdr::Galdr),
    piece!("sri-yantra", sanskrit::SriYantra),
    piece!("akshara", sanskrit::Akshara),
    piece!("nakshatra", sanskrit::Nakshatra),
    piece!("lapidaria", latin::Lapidaria),
    piece!("tessera", latin::Tessera),
    piece!("oculus", latin::Oculus),
    piece!("meander", greek::Meander),
    piece!("antikythera", greek::Antikythera),
    piece!("parthenon", greek::Parthenon),
    piece!("cuneiform", sumerian::Cuneiform),
    piece!("ziggurat", sumerian::Ziggurat),
    piece!("uruk-seal", sumerian::UrukSeal),
    piece!("stele", akkadian::Stele),
    piece!("ishtar", akkadian::Ishtar),
    piece!("mulapin", akkadian::MulApin),
    piece!("cartouche", egyptian::Cartouche),
    piece!("karnak", egyptian::Karnak),
    piece!("duat", egyptian::Duat),
    piece!("knotwork", celtic::Knotwork),
    piece!("ogham", celtic::Ogham),
    piece!("newgrange", celtic::Newgrange),
    piece!("shanshui", chinese::ShanShui),
    piece!("oracle", chinese::Oracle),
    piece!("dougong", chinese::Dougong),
    piece!("kintsugi", japanese::Kintsugi),
    piece!("kumiko", japanese::Kumiko),
    piece!("ukiyo", japanese::Ukiyo),
    piece!("petroglyph", native::Petroglyph),
    piece!("wampum", native::Wampum),
    piece!("formline", native::Formline),
    piece!("solstice", solstice::Solstice),
];
