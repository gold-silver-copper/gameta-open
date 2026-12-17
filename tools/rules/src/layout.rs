//! Workspace lint inheritance, panic restrictions and snapshot checks.

use crate::json::{Json, parse};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What `cargo metadata` says of the workspace this crate is in, or why it
/// could not be asked.
pub fn metadata() -> Result<Json, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--all-features",
            "--offline",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .map_err(|e| format!("cargo metadata could not run: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let (metadata, _) = parse(&String::from_utf8_lossy(&out.stdout))
        .ok_or("cargo metadata's output is not JSON")?;
    Ok(metadata)
}

/// A manifest takes the workspace's lint table whole: `[lints]` with
/// `workspace = true` (cargo allows nothing else beside it).
pub fn inherits_lints(manifest: &str) -> bool {
    manifest
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[lints]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .any(|line| line.replace(' ', "") == "workspace=true")
}

/// The workspace's own manifests (`metadata`'s packages that come from no
/// registry) that do not take its lint table, with how many manifests
/// there are.
pub fn without_lints(metadata: &Json) -> (usize, Vec<String>) {
    let mut members = 0;
    let mut wrong = Vec::new();
    for pkg in metadata.get("packages").map_or(&[][..], Json::list) {
        // Outside crates have a source (the registry); members have none.
        if pkg.get("source").is_some_and(|s| s.str().is_some()) {
            continue;
        }
        let Some(path) = pkg.get("manifest_path").and_then(Json::str) else {
            continue;
        };
        members += 1;
        if !std::fs::read_to_string(path).is_ok_and(|text| inherits_lints(&text)) {
            wrong.push(path.to_string());
        }
    }
    wrong.sort();
    (members, wrong)
}

/// The lints the workspace denies so that code outside tests cannot panic.
pub const NO_PANIC: &[&str] = &[
    "clippy::unwrap_used",
    "clippy::expect_used",
    "clippy::indexing_slicing",
    "clippy::panic",
    "clippy::unreachable",
    "clippy::todo",
    "clippy::unimplemented",
    "clippy::dbg_macro",
];

/// The whole group the lints of [`NO_PANIC`] are in: allowing it allows
/// each of them.
pub const NO_PANIC_GROUP: &str = "clippy::restriction";

/// The attributes in a source file that let one of [`NO_PANIC`] (or their
/// whole group) through for code that is not a test's, as (line, lint). An
/// `allow` or `expect` beside `#[cfg(test)]` is a test's, and so is
/// `cfg_attr(test, allow(..))`; under any other condition (`not(test)`, a
/// feature) it is not.
pub fn panic_allows(text: &str) -> Vec<(usize, &'static str)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let is_test = |i: usize| lines.get(i).is_some_and(|l| *l == "#[cfg(test)]");
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(line) = lines.get(i) {
        let opens = [
            "#[allow(",
            "#![allow(",
            "#[expect(",
            "#![expect(",
            "#[cfg_attr(",
            "#![cfg_attr(",
        ]
        .iter()
        .any(|open| line.starts_with(open));
        if !opens {
            i += 1;
            continue;
        }
        // The attribute, to the line that closes it.
        let mut body = String::new();
        let mut end = i;
        while let Some(l) = lines.get(end) {
            body.push_str(l);
            body.push(' ');
            if l.contains(")]") {
                break;
            }
            end += 1;
        }
        // Applied only when testing: `cfg_attr` with `test` its whole condition.
        let testing = body.split_once("cfg_attr(").is_some_and(|(_, rest)| {
            rest.split_once(',')
                .is_some_and(|(condition, _)| condition.trim() == "test")
        });
        let tests = testing || (i > 0 && is_test(i - 1)) || is_test(end + 1);
        if !tests {
            for lint in NO_PANIC.iter().chain([&NO_PANIC_GROUP]) {
                // (Not a longer name that starts the same.)
                let named = body.match_indices(lint).any(|(at, _)| {
                    !body
                        .get(at + lint.len()..)
                        .and_then(|rest| rest.chars().next())
                        .is_some_and(|c| c.is_alphanumeric() || c == '_')
                });
                if named {
                    found.push((i + 1, *lint));
                }
            }
        }
        i = end + 1;
    }
    found
}

/// Every file under `dir` with its own name, outside hidden folders and
/// those named in `skip`.
fn files(dir: &Path, skip: &[&str], out: &mut Vec<(PathBuf, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !path.is_dir() {
            out.push((path, name));
        } else if !(name.starts_with('.') || skip.contains(&name.as_str())) {
            files(&path, skip, out);
        }
    }
}

/// Every `.rs` file under `dir` that is not a test's (no `tests` folder on
/// its way, not named `tests.rs`), outside build output, `lab` and hidden
/// folders.
pub fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut all = Vec::new();
    files(dir, &["target", "lab", "tests"], &mut all);
    all.retain(|(_, name)| name.ends_with(".rs") && name != "tests.rs");
    out.extend(all.into_iter().map(|(path, _)| path));
}

/// Snapshot and golden-file testing crates forbidden across the workspace:
/// tests check laws and invariants, not frozen accidental outputs.
pub const NO_SNAPSHOT_CRATES: &[&str] = &[
    "insta",
    "expect-test",
    "snapbox",
    "goldenfile",
    "k9",
    "datatest",
];

/// Every forbidden snapshot/golden testing crate present in `metadata`'s
/// resolved packages.
pub fn snapshot_crates(metadata: &Json) -> Vec<String> {
    let mut found: Vec<String> = (metadata.get("packages").map_or(&[][..], Json::list).iter())
        .filter_map(|pkg| pkg.get("name").and_then(Json::str))
        .filter(|name| NO_SNAPSHOT_CRATES.contains(name))
        .map(str::to_string)
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Every snapshot or golden output file under `root` (`.snap` extension, or
/// a file name containing `snapshot` or `golden`), outside `.git`, `target`
/// and `lab`.
pub fn snapshot_files(root: &Path) -> Vec<String> {
    let mut all = Vec::new();
    files(root, &["target", "lab"], &mut all);
    all.retain(|(_, name)| {
        let lower = name.to_ascii_lowercase();
        lower.ends_with(".snap") || lower.contains("snapshot") || lower.contains("golden")
    });
    let shown = |path: &PathBuf| {
        path.strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string()
    };
    let mut found: Vec<String> = all.iter().map(|(path, _)| shown(path)).collect();
    found.sort();
    found
}

/// Every attribute under `root` that lets a panic through outside tests, as
/// `file:line: lint`, with how many source files were read.
pub fn panics_allowed(root: &Path) -> (usize, Vec<String>) {
    let mut files = Vec::new();
    sources(root, &mut files);
    let mut wrong = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (line, lint) in panic_allows(&text) {
            wrong.push(format!("{}:{line}: {lint}", file.display()));
        }
    }
    wrong.sort();
    (files.len(), wrong)
}
