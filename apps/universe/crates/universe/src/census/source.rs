//! The census's reading of a lens's source file: its model's state, the quantities it makes
//! and the numbers it writes out. A file is found by the lens's key (`key: "…"`); a file of
//! several lenses counts for each. Its tests (from `#[cfg(test)]` on) are left out.

use super::Kind;
use std::collections::HashMap;

/// The source of every lens of mathematics, physics and chemistry, by key, its tests left out; an error
/// for a folder or file it cannot read.
pub fn files() -> Result<HashMap<&'static str, String>, String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    files_under(
        &root,
        &[
            "universe-math/src/math",
            "universe-physics/src/phys",
            "universe-chemistry/src/chem",
        ],
    )
}

/// The source of every lens defined under `dirs` (of `root`), by key.
fn files_under(
    root: &std::path::Path,
    dirs: &[&str],
) -> Result<HashMap<&'static str, String>, String> {
    let mut out = HashMap::new();
    for dir in dirs {
        let mut paths = Vec::new();
        walk(&root.join(dir), &mut paths)?;
        for p in paths {
            let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            let code = text
                .find("#[cfg(test)]")
                .map_or(text.as_str(), |i| text.get(..i).unwrap_or(""));
            for key in keys(code) {
                if let Some(l) = crate::lens(key) {
                    out.insert(l.key, code.to_owned());
                }
            }
        }
    }
    Ok(out)
}

/// The file of every lens of mathematics, physics and chemistry, by key: its path from the crates'
/// folder (`universe-math/src/math/…`), as a node's place of making ends.
pub fn paths() -> Result<HashMap<&'static str, String>, String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = HashMap::new();
    for dir in [
        "universe-math/src/math",
        "universe-physics/src/phys",
        "universe-chemistry/src/chem",
    ] {
        let mut found = Vec::new();
        walk(&root.join(dir), &mut found)?;
        for p in found {
            let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            let rel = p
                .strip_prefix(&root)
                .map_err(|e| format!("{}: {e}", p.display()))?
                .to_string_lossy()
                .into_owned();
            for key in keys(&text) {
                if let Some(l) = crate::lens(key) {
                    out.insert(l.key, rel.clone());
                }
            }
        }
    }
    Ok(out)
}

/// Every Rust file under `dir`, with its text.
#[cfg(test)]
pub fn rust_files(dir: &std::path::Path) -> Result<Vec<(std::path::PathBuf, String)>, String> {
    let mut found = Vec::new();
    walk(dir, &mut found)?;
    found
        .into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            Ok((p, text))
        })
        .collect()
}

/// A number's methods that are a concept's law, each with its concept.
const LAW_METHODS: &[(&str, &str)] = &[
    (".sqrt()", "roots"),
    (".cbrt()", "roots"),
    (".powi(", "power"),
    (".powf(", "power"),
    (".exp()", "exponential-function"),
    (".ln()", "log-function"),
    (".log10()", "log-function"),
    (".sin()", "sine"),
    (".cos()", "cosine-tangent"),
    (".tan()", "cosine-tangent"),
    (".sin_cos()", "sine"),
    (".atan2(", "inverse-trig"),
    (".asin()", "inverse-trig"),
    (".acos()", "inverse-trig"),
    (".atan()", "inverse-trig"),
    (".hypot(", "pythagoras"),
];

/// Every call in `code` (comments left out) of a number's method that is a concept's law:
/// the concept, and what, once a call.
pub fn inline_calls(code: &str) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for line in code.lines() {
        let c = code_of(line);
        for (m, owner) in LAW_METHODS {
            for _ in c.matches(m) {
                out.push((*owner, format!("{m} ({owner})")));
            }
        }
    }
    out
}

/// The model code of a lens's file (comments left out): the bodies of the functions that
/// change its state (`step`, `set`, `poke`, `switch`, `restart`, and a form's `after`), and of
/// every function of the file they call, on down. Predictions (a row's law, computed apart)
/// and pictures are left out: they may use a number's methods.
pub fn model_code(code: &str) -> String {
    let clean: String = code.lines().map(|l| format!("{}\n", code_of(l))).collect();
    let bodies = fn_bodies(&clean);
    let after = clean
        .split("after: Some(")
        .skip(1)
        .filter_map(|r| r.split(')').next())
        .map(|n| n.rsplit("::").next().unwrap_or(n).trim().to_owned());
    let mut open: Vec<String> = ["step", "set", "poke", "switch", "restart"]
        .iter()
        .map(|s| (*s).to_owned())
        .chain(after)
        .collect();
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    while let Some(name) = open.pop() {
        if seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        for (n, body) in &bodies {
            if *n != name {
                continue;
            }
            out.push_str(body);
            out.push('\n');
            for (m, _) in &bodies {
                if !seen.contains(m) && calls(body, m) {
                    open.push(m.clone());
                }
            }
        }
    }
    out
}

/// Whether `body` calls the function or method `name`.
fn calls(body: &str, name: &str) -> bool {
    body.match_indices(name).any(|(i, _)| {
        let before = body.get(..i).and_then(|b| b.chars().next_back());
        let after = body.get(i + name.len()..).unwrap_or("");
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && (after.starts_with('(') || after.starts_with("::<"))
    })
}

/// Every `fn` of `code` with its body (from its first `{` to the brace closing it).
fn fn_bodies(code: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, _) in code.match_indices("fn ") {
        if code
            .get(..i)
            .and_then(|b| b.chars().next_back())
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            continue;
        }
        let rest = code.get(i + 3..).unwrap_or("");
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        let Some(open) = rest.find('{') else { continue };
        // A declaration with no body (`fn x(&self);`) ends before its brace: a `;` outside
        // every bracket (an array's `[f64; 3]` in the signature is inside one).
        if rest.get(..open).is_some_and(declared) || name.is_empty() {
            continue;
        }
        let mut depth = 0usize;
        let mut end = None;
        for (j, ch) in rest.get(open..).unwrap_or("").char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = Some(open + j + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(e) = end {
            out.push((name, rest.get(open..e).unwrap_or("").to_owned()));
        }
    }
    out
}

/// Whether a function's head ends in `;` (outside its brackets) before its body: a declaration.
fn declared(head: &str) -> bool {
    let mut depth = 0i32;
    head.chars().any(|c| {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        c == ';' && depth == 0
    })
}

fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for e in entries {
        let p = e.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        let kind = std::fs::metadata(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        if kind.is_dir() {
            walk(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
    Ok(())
}

/// The source of lens `key` in `files`, or an error naming it: a lens of mathematics or physics
/// with no source found is never a lens with nothing to report.
pub fn of<'a>(files: &'a HashMap<&'static str, String>, key: &str) -> Result<&'a str, String> {
    files
        .get(key)
        .map(String::as_str)
        .ok_or_else(|| format!("{key}: no source file defines it"))
}

/// The keys of the lenses a file defines: the first argument of each `Lens::new(…)` or
/// `spine::lens_of(…)`, the two ways a lens is made.
fn keys(code: &str) -> Vec<&str> {
    ["Lens::new(", "lens_of("]
        .iter()
        .flat_map(|m| code.match_indices(m))
        .filter_map(|(i, m)| code.get(i + m.len()..)?.trim_start().strip_prefix('"'))
        .filter_map(|l| l.split('"').next())
        .collect()
}

/// A line with its comment cut off, or nothing for a line that is all comment.
fn code_of(line: &str) -> &str {
    let t = line.trim_start();
    if t.starts_with("//") {
        return "";
    }
    line.find("//")
        .map_or(line, |i| line.get(..i).unwrap_or(""))
}

/// The loose ends the census reads from a lens's file.
pub fn loose_ends(code: &str) -> Vec<(Kind, String)> {
    let mut out = Vec::new();
    // State held as bare numbers: the fields of its structs.
    let mut within: Option<&str> = None;
    for line in code.lines() {
        let c = code_of(line);
        let t = c.trim();
        if within.is_none()
            && let Some(name) = struct_name(t)
        {
            within = Some(name);
            continue;
        }
        if let Some(name) = within {
            if t.starts_with('}') {
                within = None;
            } else if let Some(field) = f64_field(t) {
                out.push((Kind::F64State, format!("{name}.{field}")));
            }
        }
    }
    for (n, line) in code.lines().enumerate() {
        let c = code_of(line);
        for arg in quantity_args(c) {
            if !written_out(arg) {
                out.push((Kind::BareQuantity, format!("line {}", n + 1)));
            }
        }
        for (lit, what) in constants(c) {
            out.push((
                Kind::DuplicatedConstant,
                format!("line {}: {lit} ({what})", n + 1),
            ));
        }
    }
    out
}

/// `Name` of a line opening a struct with named fields (`pub struct Name {`).
fn struct_name(t: &str) -> Option<&str> {
    let rest = t
        .strip_prefix("pub struct ")
        .or_else(|| t.strip_prefix("pub(crate) struct "))
        .or_else(|| t.strip_prefix("struct "))?;
    let rest = rest.strip_suffix('{')?.trim_end();
    let name = rest.split(['<', ' ']).next()?;
    (!name.is_empty()).then_some(name)
}

/// The field of a line `pub name: T,` whose type holds bare numbers: `f64` or `Option<f64>`,
/// held anywhere; or `f64` inside a container (`Vec<f64>`, `[f64; 3]`, `(Q<Volt>, f64)`) that
/// code outside its module can write (`pub`, `pub(crate)`): a container kept private, where
/// no type carries what it holds (a picture's samples), is read only through its model. A
/// function's type is not state.
fn f64_field(t: &str) -> Option<&str> {
    let open = t.starts_with("pub ") || t.starts_with("pub(crate) ");
    let t = t
        .strip_prefix("pub ")
        .or_else(|| t.strip_prefix("pub(crate) "))
        .unwrap_or(t);
    let (name, ty) = t.split_once(':')?;
    let ty = ty.trim().strip_suffix(',')?;
    let bare = ty
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| w == "f64");
    let scalar = matches!(ty, "f64" | "Option<f64>");
    (bare
        && (open || scalar)
        && !ty.contains("fn(")
        && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
    .then_some(name)
}

/// The arguments of every `Q::new(…)` and `Q::<…>::new(…)` on a line.
fn quantity_args(c: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = c;
    while let Some(i) = rest.find("Q::") {
        let after = rest.get(i + 3..).unwrap_or("");
        let after = match after.strip_prefix('<') {
            Some(a) => a.split_once(">::").map_or("", |(_, b)| b),
            None => after,
        };
        rest = after;
        let Some(open) = after.strip_prefix("new(") else {
            continue;
        };
        let mut depth = 1;
        let mut end = open.len();
        for (k, ch) in open.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = k;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push(open.get(..end).unwrap_or("").trim());
    }
    out
}

/// A number written out (`2.5`, `-1e3`) or a constant's name (`ICE`, `units::YEAR_S`).
fn written_out(arg: &str) -> bool {
    let a = arg.strip_prefix('-').unwrap_or(arg);
    let number = !a.is_empty()
        && a.chars().next().is_some_and(|c| c.is_ascii_digit())
        && a.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '_' | 'e' | 'E' | '-' | '+'));
    let last = a.rsplit("::").next().unwrap_or(a);
    let constant = !last.is_empty()
        && last.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && last
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    number || constant
}

/// The constants of physics a lens should read from `constants.rs`, by value.
const KNOWN: [(f64, &str); 15] = [
    (9.806_65, "standard gravity"),
    (6.674_30e-11, "G"),
    (299_792_458., "c"),
    (6.626_070_15e-34, "h"),
    (1.602_176_634e-19, "e"),
    (1.380_649e-23, "k"),
    (6.022_140_76e23, "N_A"),
    (8.314_462_618, "R"),
    (8.854_187_812_8e-12, "ε₀"),
    (1.256_637_062_12e-6, "μ₀"),
    (5.670_374_419e-8, "σ"),
    (9.109_383_701_5e-31, "the electron's mass"),
    (1.672_621_923_69e-27, "the proton's mass"),
    (8.987_551_786_2e9, "Coulomb's constant"),
    (273.15, "the Celsius scale's zero"),
];

/// The numbers written out on a line that are a known constant's value to three or more
/// figures.
fn constants(c: &str) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    let b = c.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let starts = b.get(i).is_some_and(u8::is_ascii_digit)
            && (i == 0
                || b.get(i - 1)
                    .is_some_and(|p| !p.is_ascii_alphanumeric() && *p != b'_'));
        if !starts {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < b.len() {
            let ch = b.get(j).copied().unwrap_or(b' ');
            let sign = matches!(ch, b'-' | b'+') && matches!(b.get(j - 1), Some(b'e' | b'E'));
            if ch.is_ascii_digit() || matches!(ch, b'.' | b'_' | b'e' | b'E') || sign {
                j += 1;
            } else {
                break;
            }
        }
        let lit = c.get(i..j).unwrap_or("");
        i = j;
        let clean: String = lit.chars().filter(|c| *c != '_').collect();
        let Ok(v) = clean.trim_end_matches('.').parse::<f64>() else {
            continue;
        };
        let figures = clean
            .split(['e', 'E'])
            .next()
            .unwrap_or("")
            .chars()
            .filter(char::is_ascii_digit)
            .skip_while(|d| *d == '0')
            .count();
        if figures < 3 {
            continue;
        }
        if let Some((_, what)) = KNOWN.iter().find(|(k, _)| ((v - k) / k).abs() < 5e-4) {
            out.push((lit.to_owned(), *what));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Model code is what changes the state and what it calls; a prediction or a picture
    /// may use a number's methods.
    /// A function whose signature holds an array (`[f64; 3]`) has a body like any other; a
    /// declaration with none (`fn x(&self);`) is no function body.
    #[test]
    fn a_function_taking_an_array_is_read() {
        let code = "trait T { fn x(&self); }\n\
                    fn norm(v: [f64; 3]) -> f64 { (v[0] * v[0]).sqrt() }";
        let names: Vec<String> = fn_bodies(code).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["norm"]);
    }

    #[test]
    fn model_code_is_what_steps_and_what_it_calls() {
        let code = "impl Model for X {\n\
                    fn step(&mut self, dt: crate::Dt) { self.v = fall(self.v, dt); }\n\
                    fn observables(&self) -> V { law(self.v.sqrt()) }\n\
                    }\n\
                    fn fall(v: f64, dt: f64) -> f64 { v + dt.sin() }\n\
                    fn law(x: f64) -> f64 { x.exp() } // .cos()\n\
                    fn after(run: &mut Run) { run.x = run.y.powi(2); }\n\
                    static S: Spec = Spec { after: Some(after), ..S };\n";
        let m = model_code(code);
        let mut found: Vec<&str> = inline_calls(&m).into_iter().map(|(o, _)| o).collect();
        found.sort_unstable();
        assert_eq!(found, ["power", "sine"], "{m}");
    }

    /// What the file rules read: state in bare numbers, quantities of computed numbers, and
    /// constants written out, comments and named constants aside.
    #[test]
    fn the_rules_read_state_quantities_and_constants() {
        let code = "pub struct Pipe {\n    pub length: f64,\n    pub air: Field,\n    t: f64,\n}\n\
                    const G: Q<Metre> = Q::new(9.81);\n\
                    fn f(x: f64) -> Q<Metre> { Q::<Metre>::new(x * 2.) + Q::new(ICE) }\n\
                    // 6.674e-11 in a comment\n\
                    let v = 299_792_458. * 2.;\n";
        let got = loose_ends(code);
        let of = |k: Kind| {
            got.iter()
                .filter(|(g, _)| *g == k)
                .map(|(_, w)| w.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(of(Kind::F64State), ["Pipe.length", "Pipe.t"]);
        // Bare numbers held in containers others can write are state as bare as one (a
        // private container is read through its model; a private Option<f64> is a scalar).
        let code = "pub struct Wire {\n    pub speed: Vec<f64>,\n    pub tried: Vec<(Q<Volt>, f64)>,\n    \
                    pub p0: [f64; 3],\n    heard: [Vec<f64>; 2],\n    pub at: Option<f64>,\n    \
                    kept: Option<f64>,\n    \
                    pub walk: Walk,\n    pub law: fn(f64) -> f64,\n    pub v: Vec<Q<Metre>>,\n}\n";
        let got: Vec<String> = loose_ends(code)
            .into_iter()
            .filter(|(k, _)| *k == Kind::F64State)
            .map(|(_, w)| w)
            .collect();
        assert_eq!(
            got,
            [
                "Wire.speed",
                "Wire.tried",
                "Wire.p0",
                "Wire.at",
                "Wire.kept"
            ]
        );
        assert_eq!(of(Kind::BareQuantity), ["line 7"]);
        assert_eq!(
            of(Kind::DuplicatedConstant),
            [
                "line 6: 9.81 (standard gravity)",
                "line 9: 299_792_458. (c)"
            ]
        );
    }

    /// A source the census cannot read is an error, never a lens with nothing to report; a
    /// lens's key is found at any indentation.
    #[test]
    fn a_source_it_cannot_read_fails_loudly() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(files_under(root, &["no/such/folder"]).is_err());
        assert!(of(&HashMap::new(), "sine").is_err_and(|e| e.contains("sine")));
        // An entry whose kind cannot be read (a link to nothing) is an error naming it, never
        // a file skipped as if it were not a folder.
        let dir = std::env::temp_dir().join(format!("census-broken-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        std::os::unix::fs::symlink(dir.join("nowhere"), dir.join("broken"))
            .unwrap_or_else(|e| panic!("{e}"));
        let read = files_under(&dir, &["."]);
        assert!(
            read.as_ref().is_err_and(|e| e.contains("broken")),
            "{read:?}"
        );
        assert_eq!(
            keys("    ..Lens::new(\n        \"sine\",\n    ..spine::lens_of(\"power\", make)"),
            ["sine", "power"]
        );
    }

    /// Every lens of mathematics, physics and chemistry has its source file found.
    #[test]
    fn every_lens_has_its_source() {
        let files = files().unwrap_or_else(|e| panic!("{e}"));
        for l in crate::census::covered() {
            assert!(files.contains_key(l.key), "{}", l.key);
        }
    }
}
