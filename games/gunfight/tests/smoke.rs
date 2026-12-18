//! Exercise both paths that run the shipped game without a GPU.

#[test]
fn it_plays_headless() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_gunfight"))
        .args(["--sim", "3"])
        .output()
        .expect("the binary runs");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("gunfight: "), "{said}");
    assert!(said.contains("every place finite"), "{said}");
}

/// Save after a real shot, start an unrelated journey in a fresh process,
/// and recover the original kit through the same keys used in the window.
#[test]
fn manual_save_survives_a_process_and_a_sandbox_session() -> std::io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("gunfight-road-{}", std::process::id()));
    std::fs::create_dir(&dir)?;
    let play = |mode: &[&str], script: &str| -> std::io::Result<String> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_gunfight"))
            .args(["--script", "960x540", "--blind"])
            .args(mode)
            .env("SCRIPT_DATA_HOME", &dir)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(script.as_bytes())?;
        }
        let out = child.wait_with_output()?;
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{text}");
        Ok(text.into_owned())
    };
    let saved = play(&["--seed", "74"],
        "key tap KeyC\nframes 1\nkey tap Enter\nframes 2\nstatus\ncursor 610 270\nmouse tap left\nframes 4\nstatus\nkey tap F5\nframes 1\nquit\n")?;
    let sandbox = play(&["--world"],
        "key tap ArrowDown\nframes 1\nkey tap ArrowDown\nframes 1\nkey tap Enter\nframes 1\nkey tap ArrowUp\nframes 1\nkey tap ArrowUp\nframes 1\nkey tap Enter\nframes 3\nstatus\nquit\n")?;
    let loaded = play(&["--seed", "75"], "key tap F9\nframes 1\nstatus\nquit\n")?;
    std::fs::remove_dir_all(&dir)?;
    assert!(sandbox.contains("12:00 Clear"), "{sandbox}");
    let stock = |s: &str| s.lines().filter(|s| s.starts_with("ok status days"))
        .filter_map(|s| s.split_whitespace().find_map(|t| t.strip_prefix("rounds=")))
        .map(|n| n.parse::<usize>().unwrap()).collect::<Vec<_>>();
    let counts = stock(&saved);
    let [before, after] = counts.as_slice() else { panic!("{saved}") };
    assert!(before > after, "{saved}");
    assert!(loaded.contains("seed=74 route=column") && loaded.contains("card=none"), "{loaded}");
    assert_eq!(stock(&loaded), vec![*after]);
    Ok(())
}

/// The same starting wound kills an untreated player. The controls, not a
/// test-only healing path, must allow a dressing before the player dies.
#[test]
fn sandbox_critical_wound_can_be_stopped_or_left_to_bleed() -> std::io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut game = Command::new(env!("CARGO_BIN_EXE_gunfight"))
        .args(["--world", "--seed", "107", "--script", "700x420", "--blind"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    if let Some(mut input) = game.stdin.take() {
        for key in [
            "ArrowDown", "ArrowDown", "Enter", // Sandbox
            "ArrowUp", "ArrowUp", "ArrowUp", "Enter", // Kit and opposition
            "ArrowDown", "ArrowDown", "ArrowLeft", // Critical
            "ArrowDown", "ArrowLeft", // alone
            "ArrowDown", "ArrowDown", "Enter", // Launch
        ] {
            writeln!(input, "key tap {key}\nframes 1")?;
        }
        input.write_all(b"frames 2\nstatus\nkey tap Tab\nframes 1\nstatus\nkey tap Tab\nframes 2\n\
            key down Digit4\nwait bleed=0.00 420\nkey up Digit4\nwait state=up 600\nstatus\n\
            key tap Escape\nframes 1\nkey tap KeyR\nframes 2\nstatus\nwait state=dead 6500\nstatus\nquit\n")?;
    }
    let out = game.wait_with_output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    let mut lines = text.lines().filter(|l| l.starts_with("ok status"));
    for want in ["state=crawl", "kit=1", "state=up", "state=crawl", "state=dead"] {
        let line = lines.next().unwrap();
        assert!(line.contains(want) && line.contains("seed=107") && line.contains("left=0"), "{line}");
    }
    Ok(())
}

/// A refused picture still advances the script and the runner must report
/// failure at the end, even when every subsequent command succeeded.
#[test]
fn blind_play_reports_command_errors_at_exit() -> std::io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut game = Command::new(env!("CARGO_BIN_EXE_gunfight"))
        .args(["--script", "640x360", "--blind", "--seed", "16"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    if let Some(mut input) = game.stdin.take() {
        input.write_all(b"shot skipped.png\nstatus\nquit\n")?;
    }
    let out = game.wait_with_output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    assert!(lines.any(|line| line.starts_with("err shot")), "{text}");
    assert!(lines.any(|line| line.starts_with("ok status")), "{text}");
    assert!(lines.any(|line| line == "ok quit"), "{text}");
    assert!(!out.status.success());
    Ok(())
}
