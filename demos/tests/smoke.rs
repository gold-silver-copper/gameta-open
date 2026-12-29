//! Every screen builds its pipelines and renders a frame of each scene,
//! headless, without a GPU error and not black. Each screen is a test of its
//! own, in a process of its own (`demos smoke NAME`): a screen's GPU memory
//! is all given back when its process ends, and a screen that fails or takes
//! too long is named. Needs a Vulkan device (Mesa's software one will do) and,
//! for the maps, the demos' data, fetched the first time.

use std::process::{Command, Output};

const DEMOS: &str = env!("CARGO_BIN_EXE_demos");

/// What the launcher answers to `demos smoke NAME`.
fn smoke(name: &str) -> std::io::Result<Output> {
    Command::new(DEMOS).args(["smoke", name]).output()
}

/// The screen a test is named after.
fn screen(test: &str) -> String {
    test.replace('_', "-")
}

macro_rules! screens {
    ($($name:ident)*) => {
        $(#[test]
        fn $name() {
            let name = screen(stringify!($name));
            let out = smoke(&name).unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{name} ({}):\n{err}", out.status);
        })*

        /// No screen of the launcher is without its test.
        #[test]
        fn every_screen_has_its_test() {
            let list = smoke("--list").unwrap();
            let listed = String::from_utf8(list.stdout).unwrap();
            let tested = [$(stringify!($name)),*].map(screen);
            assert_eq!(listed.lines().collect::<Vec<_>>(), tested);
        }
    };
}

screens! {
    skywatch
    meridian
    abyss
    ephemeris
    metropolis
    deeptime
    inside
    live
    watershed
    voyagers
    signal
    weather
    journey
    pysanka
    rushnyk
    tserkva
    futhark
    galdr
    sri_yantra
    akshara
    nakshatra
    lapidaria
    tessera
    oculus
    meander
    antikythera
    parthenon
    cuneiform
    ziggurat
    uruk_seal
    stele
    ishtar
    mulapin
    cartouche
    karnak
    duat
    knotwork
    ogham
    newgrange
    shanshui
    oracle
    dougong
    kintsugi
    kumiko
    ukiyo
    petroglyph
    wampum
    formline
    solstice
    atlas
}
