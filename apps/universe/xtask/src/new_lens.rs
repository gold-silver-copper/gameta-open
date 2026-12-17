//! `cargo xtask new-lens <level> <key> [topic] [--solid | --algebra]`: a new lens's file, its
//! registry line and a test skeleton, written with the kit; with `--solid` also its scene in
//! three dimensions (a WGSL file, its line in `SCENES`, `Model::solid` and a test that the
//! scene reads the model); with `--algebra` the lens is made of a form (`universe::algebra`):
//! its formulas are its parts and its switches, its board shows each formula beside the
//! object. It builds and passes as written, ready to be made into the real model.

use crate::Result;
use std::path::{Path, PathBuf};

/// The level's folder, its crate, its `Level` variant and the topic a new lens starts with.
fn level(name: &str) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    Some(match name {
        "math" | "mathematics" => ("math", "universe-math", "Mathematics", "M"),
        "phys" | "physics" => ("phys", "universe-physics", "Physics", "4A"),
        "chem" | "chemistry" => ("chem", "universe-chemistry", "Chemistry", "5E"),
        "bio" | "biology" => ("bio", "universe-biology", "Biology", "1A"),
        "psych" | "psychology" => ("psych", "universe-psychology", "Psychology", "6A"),
        "socio" | "sociology" => ("socio", "universe-sociology", "Sociology", "7B"),
        _ => return None,
    })
}

/// What a new lens is made with.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Plain,
    /// With a scene in three dimensions.
    Solid,
    /// Made of a form.
    Algebra,
}

/// The file stem, the constant's name and the model's type name for a key.
pub fn names(key: &str) -> (String, String, String) {
    let file = key.replace('-', "_");
    let konst = file.to_uppercase();
    let ty = key
        .split('-')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect();
    (file, konst, ty)
}

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    for (path, text) in writes(root, args)? {
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    println!("now: the model, its parts (built_from), switches, the law-test; then the checklist in WORLD.md");
    Ok(())
}

/// The files a new lens writes, each path with its whole text, every one checked before any
/// is written.
fn writes(root: &Path, args: &[String]) -> Result<Vec<(PathBuf, String)>> {
    let usage = "usage: cargo xtask new-lens <math|phys|chem|bio|psych|socio> <key> [topic] [--solid | --algebra]";
    let mut mode = Mode::Plain;
    let mut words = Vec::new();
    for a in args {
        match a.as_str() {
            "--solid" if mode == Mode::Plain => mode = Mode::Solid,
            "--algebra" if mode == Mode::Plain => mode = Mode::Algebra,
            flag if flag.starts_with("--") => return Err(usage.into()),
            word => words.push(word),
        }
    }
    let (lv, key, topic) = match words.as_slice() {
        [lv, key] => (*lv, *key, None),
        [lv, key, topic] => (*lv, *key, Some(*topic)),
        _ => return Err(usage.into()),
    };
    let (dir, crate_dir, variant, default_topic) = level(lv).ok_or(usage)?;
    let topic = topic.unwrap_or(default_topic);
    if universe::TOPICS.iter().all(|(t, _)| *t != topic) {
        return Err(format!("{topic} is not one of universe::TOPICS"));
    }
    let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if !key.split('-').all(word) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err(format!("{key}: a key is lowercase words joined by '-'"));
    }
    if universe::lens(key).is_some() {
        return Err(format!("{key}: a lens with this key exists"));
    }
    let (file, konst, ty) = names(key);
    let mut folder = root.join("crates").join(crate_dir).join("src").join(dir);
    if dir == "math" {
        // A lens of mathematics is a concept of the spine, written in its branch's folder.
        let c = universe::math::spine::concept(key)
            .ok_or_else(|| format!("{key}: not a concept of universe::math::spine; add it there first"))?;
        folder = folder.join(c.branch.dir());
    } else if dir == "phys" {
        // So is a lens of physics, of physics' spine.
        let c = universe::phys::spine::concept(key)
            .ok_or_else(|| format!("{key}: not a concept of universe::phys::spine; add it there first"))?;
        folder = folder.join(c.branch.dir());
    }
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let path = folder.join(format!("{file}.rs"));
    if path.exists() {
        return Err(format!("{} exists", path.display()));
    }
    let module = folder.join("mod.rs");
    let registered = register(&read(&module)?, &file, &konst)
        .ok_or_else(|| format!("{}: no `use crate::Lens;` and LENSES list", module.display()))?;
    let lens = template(if mode == Mode::Algebra { ALGEBRA } else { TEMPLATE }, key, &konst, &ty, variant, topic);
    if mode != Mode::Solid {
        return Ok(vec![(path, lens), (module, registered)]);
    }
    // The scene, its file and its line in SCENES.
    let scenes = root.join("crates/universe-core/src/solid.rs");
    let wgsl = root.join("crates/universe-core/src/solid").join(format!("{file}.wgsl"));
    if wgsl.exists() {
        return Err(format!("{} exists", wgsl.display()));
    }
    let list = add_scene(&read(&scenes)?, &file).ok_or_else(|| format!("{}: no SCENES list", scenes.display()))?;
    Ok(vec![
        (path, with_solid(&lens, &file, &ty)),
        (module, registered),
        (wgsl, SCENE.replace("{FILE}", &file).replace("{KEY}", key)),
        (scenes, list),
    ])
}

/// The level's (or branch's) `mod.rs` with the new module above `use crate::Lens;` (or
/// `use super::*;`) and the lens last in LENSES.
pub fn register(text: &str, file: &str, konst: &str) -> Option<String> {
    let use_at = text.find("\nuse crate::Lens;").or_else(|| text.find("\nuse super::*;"))?;
    let head = "pub static LENSES: &[Lens] = &[";
    let open = text.find(head)? + head.len();
    let close = open + text.get(open..)?.find("];")?;
    // The list one lens a line, whether rustfmt left it on one line, on many or empty.
    let mut list = String::new();
    for k in text.get(open..close)?.split(',').map(str::trim).filter(|k| !k.is_empty()).chain([konst]) {
        list.push_str(&format!("\n    {k},"));
    }
    let mut out = String::with_capacity(text.len() + 64);
    out.push_str(text.get(..use_at)?);
    out.push_str(&format!("\nmod {file};\npub use {file}::*;\n"));
    out.push_str(text.get(use_at..open)?);
    out.push_str(&list);
    out.push('\n');
    out.push_str(text.get(close..)?);
    Some(out)
}

/// `solid.rs` with the scene `file` last in `SCENES`.
pub fn add_scene(text: &str, file: &str) -> Option<String> {
    let list_at = text.find("pub const SCENES: &[(&str, &str)] = &[")?;
    let end = list_at + text.get(list_at..)?.find("\n];")?;
    let mut out = String::with_capacity(text.len() + 80);
    out.push_str(text.get(..end)?);
    out.push_str(&format!("\n    (\"{file}\", include_str!(\"solid/{file}.wgsl\")),"));
    out.push_str(text.get(end..)?);
    Some(out)
}

/// The lens file with `Model::solid` (the state the scene reads) and its test added.
fn with_solid(lens: &str, file: &str, ty: &str) -> String {
    let parts = "    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {";
    let tests_end = lens.rfind("\n}").unwrap_or(lens.len());
    let mut out = String::new();
    let (head, rest) = lens.split_at(lens.find(parts).unwrap_or(0));
    out.push_str(head);
    out.push_str(&SOLID_FN.replace("{FILE}", file));
    out.push_str(rest.get(..tests_end.saturating_sub(head.len())).unwrap_or(""));
    out.push_str(&SOLID_TEST.replace("{FILE}", file).replace("{TYPE}", ty));
    out.push_str(lens.get(tests_end..).unwrap_or(""));
    out
}

/// `Model::solid` for the template: `D(0)` the share still in the vessel.
const SOLID_FN: &str = r#"    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "{FILE}",
            View {
                at: [0., -0.2, 0.],
                distance: 4.,
                yaw: 0.5,
                pitch: 0.45,
            },
        );
        // What the scene reads with D(i), from the model only: D(0) the share left.
        s.put(0, self.s.first() as f32);
        s.flat.tag(
            [0.06, 0.07],
            format!("amount left {:.2}", self.s.first()),
            ink::COOL,
            crate::Anchor::Start,
        );
        // Each part's place in the scene, in the order of `parts`: small-step works everywhere.
        s.spots = vec![None];
        Some(s)
    }
"#;

const SOLID_TEST: &str = r#"

    #[test]
    fn the_scene_reads_what_the_model_holds() {
        let mut m = {TYPE}::new(1);
        for _ in 0..20 {
            m.step(universe::dt!(0.1));
            let Some(s) = m.solid() else {
                panic!("no scene")
            };
            assert_eq!(s.scene, crate::solid::scene("{FILE}"));
            let shown = s.data.first().copied().unwrap_or(f32::NAN);
            assert!((f64::from(shown) - m.s.first()).abs() < 1e-6);
        }
    }"#;

/// The template's scene: a glass vessel on a floor, its liquid as high as `D(0)`.
const SCENE: &str = r#"// {KEY} in three dimensions. Reads D(0): the share still in the vessel (0 to 1).
// Materials are listed at the top of atlas-solid's shade.wgsl; colours come from the
// palette (INK_*), never from numbers here.

fn map_{FILE}(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.95, 0.0);
    // The vessel with a quarter cut away, toward the camera, to see the liquid inside.
    let cut = min(p.x, p.z);
    let wall = max(max(sd_cyl(p, 0.62, 0.9), -sd_cyl(p - vec3<f32>(0.0, 0.06, 0.0), 0.57, 0.9)), cut);
    o = un(o, U2(wall, 13.0));
    let h = 0.84 * clamp(D(0), 0.0, 1.0);
    if (h > 0.002) {
        o = un(o, U2(max(sd_cyl(p - vec3<f32>(0.0, -0.84 + h, 0.0), 0.565, h), cut), 4.0));
    }
    return o;
}

fn vol_{FILE}(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_{FILE}(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
"#;

fn template(text: &str, key: &str, konst: &str, ty: &str, variant: &str, topic: &str) -> String {
    text.replace("{KEY}", key)
        .replace("{CONST}", konst)
        .replace("{TYPE}", ty)
        .replace("{LEVEL}", variant)
        .replace("{TOPIC}", topic)
        .replace("{FILE}", &key.replace('-', "_"))
        // Mathematics has no size; every other lens looks at something of a power of ten of metres.
        .replace(
            "{SCALE}",
            if variant == "Mathematics" {
                ""
            } else {
                "    scale: Some(0), // the power of ten, in metres, of what it shows\n"
            },
        )
}

/// A lens that runs as written: a first-order loss stepped by the small-step integrator (so
/// it rests on mathematics at every level), drawn as a vessel emptying, checked against its
/// closed form. Replace the model; keep the shape.
const TEMPLATE: &str = r#"//! {KEY}: (one line for writers: what this lens runs, and what law appears).

use crate::kit::{self, LawPlot};
use crate::math::{Method, Stepper};
use crate::units::{Pure, Q};
use crate::{Axis, Model, Observable, Param, Plot, Row, Stage, ink};

pub(crate) const {CONST}_PARAMS: &[Param] = &[Param::new("rate", 0.1, 2., 0.5)];

#[derive(Clone)]
pub struct {TYPE} {
    /// The amount left, stepped in small steps.
    pub s: Stepper,
    pub rate: f64,
}

impl {TYPE} {
    pub fn new(_seed: u64) -> Self {
        let mut s = Stepper::new(vec![1.], 1e-3, Method::Euler);
        s.what = ("amount left", crate::units::Measure::PURE);
        Self { s, rate: 0.5 }
    }
    /// The law's prediction now: never computed the way `step` moves the model.
    pub fn law(&self) -> f64 {
        (-self.rate * self.s.t).exp()
    }
}

impl Model for {TYPE} {
    fn set(&mut self, values: &[f64]) {
        [self.rate] = kit::read(values, {CONST}_PARAMS);
    }
    fn step(&mut self, dt: universe::Dt) {
        let k = self.rate;
        self.s.advance(dt.at_most(0.1), &|_, y, d| {
            if let ([a], [da]) = (y, d) {
                *da = -k * a;
            }
        });
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Row::new("amount left", Q::<Pure>::new(self.s.first()))
                .against(Q::new(self.law()))
                .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let mut v = kit::Vessel::new([0.5, 0.15], [1.1, 0.9]);
        v.level = self.s.first() as f32;
        v.marks = 9;
        v.draw(stage);
    }
    fn plot(&self) -> Plot {
        let k = self.rate;
        LawPlot::new(
            Axis::new("time", 0., self.s.t.max(5.)).word("s"),
            Axis::new("amount left", 0., 1.1),
        )
        .law(|t| (-k * t).exp())
        .now([self.s.t, self.s.first()], ink::COOL)
        .done()
    }
    fn poke(&mut self) {
        self.s.restart(vec![1.]);
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
}

pub const {CONST}: crate::Lens = crate::Lens {
{SCALE}    built_from: &["small-step"],
    params: {CONST}_PARAMS,
    poke: Some("Again"),
    ..crate::Lens::new("{KEY}", "{KEY}", crate::Level::{LEVEL}, "{TOPIC}", |seed| {
        Box::new({TYPE}::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_meets_its_law() {
        let mut m = {TYPE}::new(1);
        m.set(&[0.5]);
        for _ in 0..50 {
            m.step(universe::dt!(0.1));
        }
        assert!(
            (m.s.first() / m.law() - 1.).abs() < 0.01,
            "{} {}",
            m.s.first(),
            m.law()
        );
    }
}
"#;

/// A lens made of a form that runs as written: the same first-order loss as [`TEMPLATE`], its
/// formulas as nodes (y = ∫ −k·y dt from 1), the loss a part that can be taken away (its
/// switch comes from the form), drawn as a vessel emptying with each formula placed where it
/// is at work, checked against the closed form. Replace the form; keep the shape.
const ALGEBRA: &str = r#"//! {KEY}: (one line for writers: what this lens runs, and what law appears), made of its
//! formulas.

use crate::algebra::{self, Algebra, Form, Run, Spec};
use crate::kit::{self, LawPlot};
use crate::units::{Pure, Q};
use crate::{Axis, Observable, Param, Plot, Row, Stage, ink};

pub(crate) const {CONST}_PARAMS: &[Param] = &[Param::new("rate", 0.1, 2., 0.5)];

/// The formulas: the parameter k, the amount y = ∫ r dt from y₀, its rate r = −k·y. The
/// rate is a part: taken away (it is then 0), nothing leaves.
pub fn {FILE}_form() -> Form {
    let mut f = Form::new();
    let k = f.param(0, "k");
    let start = f.constant(1., "y₀");
    let y = f.integral(Some(start));
    f.name(y, "y");
    let minus = f.neg(k);
    let r = f.product(&[minus, y]);
    f.name(r, "r");
    f.term(r, "the loss");
    f.feed(y, r);
    f.root = y;
    f
}

/// The law: never computed the way the form moves.
fn law(run: &Run, t: f64) -> f64 {
    (-run.get_param(0) * t).exp()
}

fn rows(run: &Run) -> Vec<Observable> {
    vec![
        Row::new("amount left", Q::<Pure>::new(run.get("y")))
            .against(Q::new(law(run, run.t())))
            .row(),
    ]
}

/// The vessel's corners on the stage.
const VESSEL: ([f32; 2], [f32; 2]) = ([0.5, 0.15], [1.1, 0.9]);

fn draw(run: &Run, stage: &mut Stage) {
    let mut v = kit::Vessel::new(VESSEL.0, VESSEL.1);
    v.level = run.get("y") as f32;
    v.marks = 9;
    v.draw(stage);
}

fn plot(run: &Run) -> Plot {
    let k = run.get_param(0);
    LawPlot::new(
        Axis::new("time", 0., run.t().max(5.)).word("s"),
        Axis::new("amount left", 0., 1.1),
    )
    .law(move |t| (-k * t).exp())
    .now([run.t(), run.get("y")], ink::COOL)
    .done()
}

/// Each formula where it is at work: the amount at the liquid's top, the loss just under it.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ((x0, y0), (x1, y1)) = ((VESSEL.0[0], VESSEL.0[1]), (VESSEL.1[0], VESSEL.1[1]));
    let top = y1 - (y1 - y0) * run.get("y") as f32;
    let n = |name: &str, p: [f32; 2]| run.form.named(name).map(|i| (i, p));
    [
        n("y", [(x0 + x1) / 2., top]),
        n("r", [x1 - 0.05, top + 0.05]),
        n("k", [x0 - 0.05, y1 - 0.05]),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub static {CONST}_SPEC: Spec = Spec {
    h: 1e-3,
    ..Spec::new({FILE}_form, rows, draw, plot, places)
};

pub const {CONST}: crate::Lens = crate::Lens {
{SCALE}    built_from: &["small-step"],
    params: {CONST}_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::Lens::new("{KEY}", "{KEY}", crate::Level::{LEVEL}, "{TOPIC}", |_| {
        Box::new(Algebra::new(&{CONST}_SPEC, {CONST}_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_form_meets_its_law_and_without_its_loss_does_not() {
        let mut m = Algebra::new(&{CONST}_SPEC, {CONST}_PARAMS);
        for _ in 0..50 {
            m.step(universe::dt!(0.1));
        }
        let (y, l) = (m.run.get("y"), law(&m.run, m.run.t()));
        assert!((y / l - 1.).abs() < 0.01, "{y} {l}");
        m.switch(0, false);
        for _ in 0..50 {
            m.step(universe::dt!(0.1));
        }
        assert!((m.run.get("y") - 1.).abs() < 1e-9);
    }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_lens_is_one_module_line_and_one_registry_line() {
        let text = "mod a;\npub use a::*;\n\nuse crate::Lens;\n\npub static LENSES: &[Lens] = &[\n    A,\n];\n";
        let out = register(text, "light_box", "LIGHT_BOX").unwrap_or_default();
        let at = |needle: &str| out.find(needle).unwrap_or(usize::MAX);
        assert!(at("pub use light_box::*;") < at("use crate::Lens;"));
        assert!(at("    A,") < at("    LIGHT_BOX,") && at("    LIGHT_BOX,") < at("];"));
        assert_eq!(out.len(), text.len() + "\nmod light_box;\npub use light_box::*;\n\n    LIGHT_BOX,".len());
        assert_eq!(names("light-box"), ("light_box".into(), "LIGHT_BOX".into(), "LightBox".into()));
        assert!(register("no list here", "a", "A").is_none());
    }

    /// A key is lowercase words joined by single hyphens, and nothing follows the topic but a
    /// mode: anything else is refused before a file is read.
    #[test]
    fn a_new_lens_takes_its_arguments_exactly() {
        let refused = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
            run(Path::new("/no-such-root"), &args).err().unwrap_or_default()
        };
        for key in ["a--b", "a-", "-a"] {
            assert!(refused(&["chem", key]).contains("lowercase words"), "{key}");
        }
        assert!(refused(&["chem", "new-thing", "5E", "more"]).starts_with("usage"));
        assert!(refused(&["chem", "new-thing", "--sold"]).starts_with("usage"));
    }

    #[test]
    fn a_solid_lens_adds_its_scene_its_solid_and_its_test() {
        let text = "pub const SCENES: &[(&str, &str)] = &[\n    (\"a\", include_str!(\"solid/a.wgsl\")),\n];\n";
        let out = add_scene(text, "light_box").unwrap_or_default();
        let at = |needle: &str| out.find(needle).unwrap_or(usize::MAX);
        assert!(at("(\"a\"") < at("(\"light_box\", include_str!(\"solid/light_box.wgsl\")),"));
        assert!(at("light_box") < at("];"));
        let lens = with_solid(
            &template(TEMPLATE, "light-box", "LIGHT_BOX", "LightBox", "Physics", "4A"),
            "light_box",
            "LightBox",
        );
        assert!(lens.contains("fn solid(&self)") && lens.contains("\"light_box\""));
        assert!(lens.find("fn solid(&self)") < lens.find("fn parts(&self)"));
        assert!(lens.contains("fn the_scene_reads_what_the_model_holds"));
        assert!(lens.trim_end().ends_with('}'));
        assert!(SCENE.contains("map_{FILE}") && SCENE.contains("vol_{FILE}") && SCENE.contains("paint_{FILE}"));
    }
}
