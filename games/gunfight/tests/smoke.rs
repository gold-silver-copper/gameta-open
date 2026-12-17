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
