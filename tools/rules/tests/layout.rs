//! Test the lint and snapshot checks on small examples.

mod dice;

use dice::Dice;
use rules::layout;

#[test]
fn a_manifest_takes_the_lint_table_whole_or_not_at_all() {
    for takes in [
        "[package]\nname = \"x\"\n\n[lints]\nworkspace = true\n",
        "[lints]\nworkspace=true",
        "  [lints]  \n\n\tworkspace   =   true  \n[dependencies]\n",
    ] {
        assert!(layout::inherits_lints(takes), "{takes:?}");
    }
    for takes_none in [
        "",
        "[package]\nname = \"x\"\n",
        "[lints.clippy]\nunwrap_used = \"deny\"\n",
        "[lints]\n[dependencies]\nworkspace = true\n",
        "[lints]\nworkspace = false\n",
        "[lints]\n# workspace = true\n",
        "[workspace.lints]\nworkspace = true\n",
        "workspace = true\n[lints]\n",
    ] {
        assert!(!layout::inherits_lints(takes_none), "{takes_none:?}");
    }
}

#[test]
fn an_allowed_panic_is_found_unless_it_is_a_test_s() {
    let found = |text: &str| layout::panic_allows(text);
    // Each lint named, with the line the attribute starts on.
    assert_eq!(
        found("#![allow(clippy::unwrap_used, clippy::indexing_slicing)]\nfn main() {}\n"),
        [(1, "clippy::unwrap_used"), (1, "clippy::indexing_slicing")]
    );
    assert_eq!(
        found(
            "fn a() {}\n    #[expect(\n        clippy::unreachable,\n        reason = \"x\"\n    )]\nfn b() {}\n#[allow(clippy::todo)] // why\nfn c() {}"
        ),
        [(2, "clippy::unreachable"), (7, "clippy::todo")]
    );
    for lint in layout::NO_PANIC {
        assert_eq!(
            found(&format!("#[allow({lint})]\nfn a() {{}}")),
            [(1, *lint)]
        );
        assert_eq!(
            found(&format!("#![expect(dead_code, {lint}, reason = \"x\")]")),
            [(1, *lint)]
        );
    }
    // A test's: beside `#[cfg(test)]`, before or after, or only when testing.
    let tests = "#[cfg(test)]\n#[allow(clippy::panic)]\nmod tests {}\n\
        #[allow(\n    clippy::unwrap_used,\n)]\n#[cfg(test)]\nmod more {}\n\
        #![cfg_attr(test, allow(clippy::panic))]\n#[cfg_attr(test, expect(clippy::unwrap_used))]\nfn a() {}\n";
    assert_eq!(found(tests), []);
    // Other lints, and longer names that start the same.
    assert_eq!(
        found(
            "#[allow(clippy::panic_in_result_fn, clippy::too_many_lines, dead_code)]\nfn c() {}\n"
        ),
        []
    );
    assert_eq!(
        found("#[allow(clippy::unwrap_used_in_tests)]\n#[allow(xclippy::panics)]"),
        []
    );
    // Not an attribute: in a comment, in a string, nothing at all.
    assert_eq!(
        found("// #[allow(clippy::panic)]\nlet s = \"#[allow(clippy::panic)]\";\n\n"),
        []
    );
    assert_eq!(found(""), []);
}

#[test]
fn a_panic_allowed_by_another_door_is_found_too() {
    let found = |text: &str| layout::panic_allows(text);
    // Outside tests by its own condition.
    assert_eq!(
        found("#[cfg_attr(not(test), allow(clippy::unwrap_used))]\nfn a() {}"),
        [(1, "clippy::unwrap_used")]
    );
    assert_eq!(
        found("#![cfg_attr(feature = \"fast\", allow(clippy::indexing_slicing))]"),
        [(1, "clippy::indexing_slicing")]
    );
    assert_eq!(
        found(
            "fn a() {}\n#[cfg_attr(\n    any(test, debug_assertions),\n    expect(clippy::panic)\n)]\nfn b() {}"
        ),
        [(2, "clippy::panic")]
    );
    // What the workspace has today is no door: other lints under a condition.
    assert_eq!(
        found("#[cfg_attr(not(test), allow(dead_code))]\nfn a() {}"),
        []
    );
    // The whole group the lints are in.
    assert_eq!(
        found("#![allow(clippy::restriction)]"),
        [(1, "clippy::restriction")]
    );
    assert_eq!(
        found("#[cfg(test)]\n#[allow(clippy::restriction)]\nmod tests {}"),
        []
    );
}

#[test]
fn any_lines_at_all_are_read() {
    let mut dice = Dice::new(4);
    let parts = [
        "#[allow(",
        "#![expect(",
        "#[cfg(test)]",
        ")]",
        "clippy::panic",
        "clippy::unwrap_used",
        ",",
        "\n",
        "\n",
        " ",
        "#[cfg_attr(",
        "test",
        "not(test)",
        "fn a() {}",
        "é",
        "clippy::panicky",
    ];
    for _ in 0..2_000 {
        let text: String = (0..dice.below(30)).map(|_| dice.pick(&parts)).collect();
        let found = layout::panic_allows(&text);
        let lines = text.lines().count();
        assert!(
            found
                .iter()
                .all(|(line, lint)| (1..=lines).contains(line) && text.contains(lint)),
            "{text:?}: {found:?}"
        );
        assert_eq!(found, layout::panic_allows(&text));
    }
}

#[test]
fn snapshot_crates_and_files_are_found() {
    let meta = rules::json::parse(
        r#"{"packages":[{"name":"gameta"},{"name":"insta"},{"name":"expect-test"}]}"#,
    )
    .expect("valid json")
    .0;
    assert_eq!(layout::snapshot_crates(&meta), ["expect-test", "insta"]);

    let dir = std::env::temp_dir().join(format!("gameta-rules-snap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("ok.rs"), "").unwrap();
    std::fs::write(dir.join("foo.snap"), "").unwrap();
    std::fs::write(dir.join("sub/golden_output.tsv"), "").unwrap();
    std::fs::write(dir.join("sub/ui_snapshot.png"), "").unwrap();
    let found = layout::snapshot_files(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        found,
        ["foo.snap", "sub/golden_output.tsv", "sub/ui_snapshot.png"]
    );
}
