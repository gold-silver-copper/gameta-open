//! WGSL names as Rust identifiers.

/// Names the generated code uses for itself: nothing from the WGSL may take
/// them.
pub(crate) const RESERVED: &[&str] = &[
    "g", "words", "wgsl_i", "Globals", "wgsl_rt", "glam", "core", "std", "Self", "Default",
];

/// Rust's keywords that can be written raw (`r#type`).
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do", "dyn",
    "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let",
    "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return",
    "static", "struct", "trait", "true", "try", "type", "typeof", "unsafe", "unsized", "use",
    "virtual", "where", "while", "yield",
];

/// Those that cannot, and the lone underscore.
const NEVER: &[&str] = &["self", "Self", "super", "crate", "_"];

/// `name` as a Rust identifier: itself, unless Rust keeps the word.
pub(crate) fn ident(name: &str) -> String {
    if KEYWORDS.contains(&name) {
        format!("r#{name}")
    } else if NEVER.contains(&name) {
        format!("{name}_")
    } else {
        name.to_owned()
    }
}

/// Whether `name` could be one of a function's own temporaries (`_e12`).
pub(crate) fn is_temporary(name: &str) -> bool {
    name.strip_prefix("_e")
        .is_some_and(|rest| rest.bytes().all(|b| b.is_ascii_digit()))
}
