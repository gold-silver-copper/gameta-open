//! Every screen builds its pipelines and renders a frame of each scene,
//! headless, without a GPU error and not black. Each screen runs in a
//! process of its own (`demos smoke NAME`), one after another: a screen's
//! GPU memory is all given back when its process ends, and only one
//! process uses the GPU at a time. Needs a GPU and the demos' data.

use std::process::Command;

const DEMOS: &str = env!("CARGO_BIN_EXE_demos");

#[test]
fn every_screen_renders_in_its_own_process() {
    let list = Command::new(DEMOS)
        .args(["smoke", "--list"])
        .output()
        .unwrap();
    let screens = String::from_utf8(list.stdout).unwrap();
    assert!(screens.lines().count() >= 14, "screens: {screens}");
    let mut failed = Vec::new();
    for name in screens.lines() {
        let out = Command::new(DEMOS).args(["smoke", name]).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        eprintln!("{name}: {}\n{err}", out.status);
        if !out.status.success() {
            failed.push(format!("{name} ({}):\n{err}", out.status));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
