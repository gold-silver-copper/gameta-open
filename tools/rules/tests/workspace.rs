//! The workspace's rules, run over the workspace itself: its manifests as
//! cargo resolves them, and every source file. A rule that fails names
//! what breaks it, one line each.

use rules::json::Json;
use rules::{layout, root};

/// What cargo says of the workspace.
fn metadata() -> Json {
    let metadata = layout::metadata();
    assert!(metadata.is_ok(), "{metadata:?}");
    metadata.unwrap_or(Json::Null)
}

/// One lint table for everything: a member with lints of its own, or none,
/// is checked by other rules than the rest.
#[test]
fn every_member_inherits_the_workspace_lints() {
    let (members, wrong) = layout::without_lints(&metadata());
    assert!(members > 0, "found no workspace members");
    assert!(
        wrong.is_empty(),
        "no `[lints] workspace = true` in:\n{}",
        wrong.join("\n")
    );
}

/// The lint table has no way round it outside tests: no library, binary,
/// example, bench or build script switches off a lint that keeps code from
/// panicking. (Such code handles the missing value, or returns the error.)
#[test]
fn nothing_outside_tests_allows_a_panic() {
    let (files, wrong) = layout::panics_allowed(&root());
    assert!(files > 0, "found no source files");
    assert!(
        wrong.is_empty(),
        "allowed outside tests:\n{}",
        wrong.join("\n")
    );
}

/// No snapshot or golden-file testing crates or artifacts live in the
/// workspace: tests check invariants and laws, not frozen accidental outputs.
#[test]
fn no_snapshot_or_golden_tests_in_the_workspace() {
    let crates = layout::snapshot_crates(&metadata());
    assert!(
        crates.is_empty(),
        "forbidden snapshot/golden testing crates in workspace:\n{}",
        crates.join("\n")
    );
    let files = layout::snapshot_files(&root());
    assert!(
        files.is_empty(),
        "forbidden snapshot/golden files in workspace:\n{}",
        files.join("\n")
    );
}
