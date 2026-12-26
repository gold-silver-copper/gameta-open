//! Bench only (never merged): two builds of one program, played in turn on one machine.
use std::process::Command;

fn sh(line: &str) -> bool {
    let out = Command::new("sh").args(["-c", line]).output().unwrap();
    if !out.status.success() {
        println!("FAILED {line}\n{}", String::from_utf8_lossy(&out.stderr).lines().rev().take(8).collect::<Vec<_>>().join("\n"));
    }
    out.status.success()
}

fn main() {
    for (name, branch) in [("old", "inst/cheaper-old"), ("new", "inst/cheaper-new")] {
        let line = format!(
            "cd .. && git fetch -q --depth 1 origin {branch} && git worktree add -q --detach /tmp/{name} FETCH_HEAD && cd /tmp/{name} && CARGO_TARGET_DIR=/tmp/built cargo build -q --locked --release -p compose --example songtime && cp /tmp/built/release/examples/songtime /tmp/songtime-{name}"
        );
        if !sh(&line) {
            return;
        }
        println!("BUILT {name}");
    }
    for _ in 0..3 {
        for name in ["old", "new"] {
            let out = Command::new(format!("/tmp/songtime-{name}")).arg(name).output().unwrap();
            for l in String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.starts_with("COST")) {
                println!("{l}");
            }
        }
    }
}
