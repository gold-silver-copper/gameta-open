//! The type-level integers the dimensions are written with, −8 to 8, and their sums,
//! differences and halves, as tables: `units.rs` includes what this writes.

use std::fmt::Write;

const LOW: i32 = -8;
const HIGH: i32 = 8;

fn name(v: i32) -> String {
    match v {
        0 => "Z".to_owned(),
        v if v > 0 => format!("P{v}"),
        v => format!("N{}", -v),
    }
}

fn main() {
    let mut s = String::new();
    for v in LOW..=HIGH {
        let n = name(v);
        let _ = writeln!(
            s,
            "/// The whole number {v}, as a type.\n#[derive(Clone, Copy, Debug)]\npub struct {n};\nimpl Int for {n} {{\n    const V: i8 = {v};\n}}"
        );
        if v % 2 == 0 {
            let _ = writeln!(
                s,
                "impl Half for {n} {{\n    type Out = {};\n}}",
                name(v / 2)
            );
        }
        for w in LOW..=HIGH {
            if (LOW..=HIGH).contains(&(v + w)) {
                let _ = writeln!(
                    s,
                    "impl Plus<{}> for {n} {{\n    type Out = {};\n}}",
                    name(w),
                    name(v + w)
                );
            }
            if (LOW..=HIGH).contains(&(v - w)) {
                let _ = writeln!(
                    s,
                    "impl Minus<{}> for {n} {{\n    type Out = {};\n}}",
                    name(w),
                    name(v - w)
                );
            }
        }
    }
    let out = std::env::var_os("OUT_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = out {
        let _ = std::fs::write(dir.join("ints.rs"), s);
    }
    println!("cargo::rerun-if-changed=build.rs");
}
