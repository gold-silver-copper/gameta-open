//! WGSL in, Rust source out.
//!
//! A world drawn by a shader is also stood on, hooked and tested on the CPU,
//! where there may be no GPU at all. So the same WGSL is compiled to native
//! Rust at build time: [`transpile`] parses and validates it with naga and
//! writes each of its functions as a Rust function, to be `include!`d.
//!
//! What the generated source holds, and needs (only `glam` and `std`):
//!
//! - every WGSL struct as a `pub struct` with public fields, whose
//!   `Default` is WGSL's zero value, and every module `const` as a
//!   `pub const`;
//! - `Globals<'a>`, a field for each uniform and storage variable: a
//!   `&'a T`, or a `&'a [T]` for a runtime-sized array. A struct such a
//!   variable holds also gets `WORDS` and `from_words`, which read it from
//!   the words of the GPU's own buffer, and a runtime-sized array `x` gets
//!   `x_from_words`, which reads all of its elements;
//! - every function `fn f(a: T) -> R` as `pub fn f(g: &Globals, a: T) -> R`.
//!   Every function takes `g`, whether it reads a global or not, so a call
//!   never depends on what its callee happens to touch;
//! - a `ptr<function, T>` parameter as `&mut T`; a private variable that is
//!   never written as a `pub static`.
//!
//! The functions keep WGSL's meaning where Rust's differs (integers wrap,
//! division by zero gives the dividend, an index out of range reads the
//! nearest element) and cannot panic.
//!
//! What cannot be translated is left out with a comment saying why, and so
//! is whatever calls it; [`Options::strict`] makes that an error instead.
//! That is: entry points; textures, samplers, atomics, derivatives and
//! `discard`; overrides; matrices that are not square; scalars that are not
//! 32 bits wide; the `pack`/`unpack` builtins and `quantizeToF16`; writes to
//! a storage buffer; a pointer to a global passed to a function. A private
//! variable that is written is an error outright, since nothing could hold
//! it.
//!
//! In a build script, and then in the crate:
//!
//! ```text
//! let rust = wgsl2rs::transpile(&wgsl, &wgsl2rs::Options::default())?;
//! std::fs::write(out_dir.join("world.rs"), rust)?;
//!
//! mod world { include!(concat!(env!("OUT_DIR"), "/world.rs")); }
//! let scene = world::Scene::from_words(uniform_words);
//! let balls = world::balls_from_words(storage_words);
//! let g = world::Globals { scene: &scene, balls: &balls };
//! let d = world::field(&g, glam::Vec3::ZERO);
//! ```

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use naga::{
    AddressSpace, ArraySize, Constant, Expression, Function, GlobalVariable, Handle, Literal,
    Module, Scalar, ScalarKind, Type, TypeInner, VectorSize,
};

mod func;
mod names;

/// How [`transpile`] writes its Rust.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Put `#[allow(...)]` on every generated item for the lints machine
    /// written code trips (unused names, needless parentheses, clippy's
    /// style). An `include!`d file cannot carry them for itself.
    pub allow_lints: bool,
    /// Fail when a function, constant, struct or global has to be left
    /// out, rather than leaving a comment in its place. Entry points are
    /// always left out.
    pub strict: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            allow_lints: true,
            strict: false,
        }
    }
}

/// WGSL in, Rust source out: a module body (no `mod` wrapper) to be
/// `include!`d. `Err` says what is wrong with the WGSL, or names the
/// construct that cannot be translated and the function it is in.
pub fn transpile(wgsl: &str, opts: &Options) -> Result<String, String> {
    let module = naga::front::wgsl::parse_str(wgsl).map_err(|e| e.emit_to_string(wgsl))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .map_err(|e| e.emit_to_string(wgsl))?;
    Gen::new(&module, &info, opts).run()
}

/// The lints the generated items allow.
const ALLOW: &str = "#[allow(unused, unreachable_code, non_snake_case, non_camel_case_types, \
                     non_upper_case_globals, clippy::all, clippy::indexing_slicing)]\n";

/// What a value is, as far as writing Rust for it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Scalar(ScalarKind),
    Vector(VectorSize, ScalarKind),
    /// A square matrix of floats, by its side.
    Matrix(VectorSize),
    Array(Handle<Type>, ArraySize),
    Struct(Handle<Type>),
    Other,
}

/// A struct as it is written.
pub(crate) struct StructInfo {
    pub name: String,
    pub fields: Vec<String>,
    /// Whether its last member is a runtime-sized array, held as a slice.
    pub lifetime: bool,
}

/// How a module-scope variable is reached from a function.
pub(crate) enum GlobalKind {
    /// `g.name: &T`.
    Resource,
    /// `g.name: &[T]`.
    Slice,
    /// A static of its own name.
    Private,
}

/// One module's translation: the names everything was given, or why it was
/// left out.
pub(crate) struct Gen<'m> {
    pub module: &'m Module,
    pub info: &'m ModuleInfo,
    opts: Options,
    /// Every module-scope name written, and the names kept for the
    /// generated code itself.
    taken: HashSet<String>,
    structs: HashMap<Handle<Type>, Result<StructInfo, String>>,
    constants: HashMap<Handle<Constant>, Result<String, String>>,
    globals: HashMap<Handle<GlobalVariable>, Result<(String, GlobalKind), String>>,
    functions: HashMap<Handle<Function>, Result<String, String>>,
    /// The zero each runtime-sized array's element type reads as when the
    /// array is empty, by that type.
    zeros: HashMap<Handle<Type>, String>,
    /// What was left out, and why.
    notes: Vec<String>,
    /// What cannot be left out: the whole translation fails.
    pub fatal: std::cell::RefCell<Vec<String>>,
}

pub(crate) fn scalar_ty(scalar: Scalar) -> Result<&'static str, String> {
    match (scalar.kind, scalar.width) {
        (ScalarKind::Float, 4) => Ok("f32"),
        (ScalarKind::Sint, 4) => Ok("i32"),
        (ScalarKind::Uint, 4) => Ok("u32"),
        (ScalarKind::Bool, _) => Ok("bool"),
        (kind, width) => Err(format!("a {width}-byte {kind:?} scalar")),
    }
}

pub(crate) fn vec_ty(size: VectorSize, kind: ScalarKind) -> Result<String, String> {
    let prefix = match kind {
        ScalarKind::Float => "",
        ScalarKind::Sint => "I",
        ScalarKind::Uint => "U",
        ScalarKind::Bool => "B",
        other => return Err(format!("a vector of {other:?}")),
    };
    Ok(format!("glam::{prefix}Vec{}", size as usize))
}

pub(crate) fn zero_scalar(kind: ScalarKind) -> &'static str {
    match kind {
        ScalarKind::Sint => "0i32",
        ScalarKind::Uint => "0u32",
        ScalarKind::Bool => "false",
        _ => "0.0f32",
    }
}

/// A literal as Rust, in parentheses when negative so a method can be
/// called on it.
pub(crate) fn literal(literal: Literal) -> Result<String, String> {
    Ok(match literal {
        Literal::F32(v) if v.is_nan() => "f32::NAN".into(),
        Literal::F32(f32::INFINITY) => "f32::INFINITY".into(),
        Literal::F32(f32::NEG_INFINITY) => "f32::NEG_INFINITY".into(),
        Literal::F32(v) if v.is_sign_negative() => format!("({v:?}f32)"),
        Literal::F32(v) => format!("{v:?}f32"),
        Literal::I32(v) if v < 0 => format!("({v}i32)"),
        Literal::I32(v) => format!("{v}i32"),
        Literal::U32(v) => format!("{v}u32"),
        Literal::Bool(v) => format!("{v}"),
        other => {
            return Err(format!(
                "the literal {other:?} (only 32-bit numbers and bool)"
            ));
        }
    })
}

pub(crate) const XYZW: [&str; 4] = ["x", "y", "z", "w"];
pub(crate) const AXES: [&str; 4] = ["x_axis", "y_axis", "z_axis", "w_axis"];

/// A vector's component `i`, or a matrix's column `i`, by name.
pub(crate) fn part(names: &'static [&'static str; 4], i: usize) -> Result<&'static str, String> {
    names
        .get(i)
        .copied()
        .ok_or_else(|| format!("component {i} of a vector or matrix"))
}

/// What `handle` was written as, or why it was left out.
fn declared<'a, T, V>(
    written: &'a HashMap<Handle<T>, Result<V, String>>,
    handle: Handle<T>,
    what: &str,
) -> Result<&'a V, String> {
    let found = written.get(&handle);
    let found = found.ok_or_else(|| format!("a {what} that was not declared"))?;
    found.as_ref().map_err(String::clone)
}

impl<'m> Gen<'m> {
    fn new(module: &'m Module, info: &'m ModuleInfo, opts: &Options) -> Self {
        Self {
            module,
            info,
            opts: *opts,
            taken: names::RESERVED.iter().map(|s| (*s).to_owned()).collect(),
            structs: HashMap::new(),
            constants: HashMap::new(),
            globals: HashMap::new(),
            functions: HashMap::new(),
            zeros: HashMap::new(),
            notes: Vec::new(),
            fatal: std::cell::RefCell::new(Vec::new()),
        }
    }

    fn allow(&self) -> &'static str {
        if self.opts.allow_lints { ALLOW } else { "" }
    }

    /// A module-scope name no other has: `base`, made an identifier.
    fn name(&mut self, base: &str) -> String {
        let mut name = names::ident(base);
        while self.taken.contains(&name) {
            name.push('_');
        }
        self.taken.insert(name.clone());
        name
    }

    pub fn is_taken(&self, name: &str) -> bool {
        self.taken.contains(name)
    }

    pub fn shape_of(&self, ty: Handle<Type>) -> (Shape, bool) {
        self.shape_inner(&self.module.types[ty].inner, Some(ty))
    }

    /// A type's shape, and whether it is a pointer to that shape.
    pub fn shape_inner(&self, inner: &TypeInner, handle: Option<Handle<Type>>) -> (Shape, bool) {
        let scalar = |s: Scalar| scalar_ty(s).is_ok().then_some(s.kind);
        let shape = match *inner {
            TypeInner::Scalar(s) => scalar(s).map(Shape::Scalar),
            TypeInner::Vector { size, scalar: s } => scalar(s).map(|k| Shape::Vector(size, k)),
            TypeInner::Matrix {
                columns,
                rows,
                scalar: s,
            } => (columns == rows && scalar_ty(s) == Ok("f32")).then_some(Shape::Matrix(columns)),
            TypeInner::Array { base, size, .. } => Some(Shape::Array(base, size)),
            TypeInner::Struct { .. } => handle.map(Shape::Struct),
            TypeInner::Pointer { base, .. } => return (self.shape_of(base).0, true),
            TypeInner::ValuePointer {
                size, scalar: s, ..
            } => {
                let shape =
                    scalar(s).map(|k| size.map_or(Shape::Scalar(k), |n| Shape::Vector(n, k)));
                return (shape.unwrap_or(Shape::Other), true);
            }
            _ => None,
        };
        (shape.unwrap_or(Shape::Other), false)
    }

    /// A type as Rust.
    pub fn ty(&self, ty: Handle<Type>) -> Result<String, String> {
        match self.module.types[ty].inner {
            TypeInner::Scalar(s) => scalar_ty(s).map(str::to_owned),
            TypeInner::Vector { size, scalar } => {
                scalar_ty(scalar)?;
                vec_ty(size, scalar.kind)
            }
            TypeInner::Matrix {
                columns,
                rows,
                scalar,
            } => {
                if columns != rows || scalar_ty(scalar)? != "f32" {
                    return Err(format!(
                        "a mat{}x{} of {:?} (only square f32 matrices)",
                        columns as usize, rows as usize, scalar.kind
                    ));
                }
                Ok(format!("glam::Mat{}", columns as usize))
            }
            TypeInner::Array {
                base,
                size: ArraySize::Constant(n),
                ..
            } => Ok(format!("[{}; {n}]", self.ty(base)?)),
            TypeInner::Array { .. } => {
                Err("a runtime-sized or override-sized array as a value".into())
            }
            TypeInner::Struct { .. } => {
                let s = self.strukt(ty)?;
                Ok(if s.lifetime {
                    format!("{}<'a>", s.name)
                } else {
                    s.name.clone()
                })
            }
            TypeInner::Image { .. } => Err("a texture".into()),
            TypeInner::Sampler { .. } => Err("a sampler".into()),
            TypeInner::Atomic(_) => Err("an atomic".into()),
            TypeInner::Pointer { .. } | TypeInner::ValuePointer { .. } => {
                Err("a pointer as a value".into())
            }
            _ => Err("a type with no Rust counterpart".into()),
        }
    }

    pub fn strukt(&self, ty: Handle<Type>) -> Result<&StructInfo, String> {
        declared(&self.structs, ty, "struct")
    }

    /// A type's zero value, as an expression a `const` can hold.
    pub fn zero(&self, ty: Handle<Type>) -> Result<String, String> {
        Ok(match self.module.types[ty].inner {
            TypeInner::Scalar(s) => {
                scalar_ty(s)?;
                zero_scalar(s.kind).to_owned()
            }
            TypeInner::Vector { size, scalar } => {
                let zero = if scalar.kind == ScalarKind::Bool {
                    "FALSE"
                } else {
                    "ZERO"
                };
                format!("{}::{zero}", vec_ty(size, scalar.kind)?)
            }
            TypeInner::Matrix { .. } => format!("{}::ZERO", self.ty(ty)?),
            TypeInner::Array {
                base,
                size: ArraySize::Constant(n),
                ..
            } => {
                format!("[{}; {n}]", self.zero(base)?)
            }
            TypeInner::Array { .. } => "&[]".to_owned(),
            TypeInner::Struct { ref members, .. } => {
                let s = self.strukt(ty)?;
                let mut out = format!("{} {{ ", s.name);
                for (field, member) in s.fields.iter().zip(members) {
                    let _ = write!(out, "{field}: {}, ", self.zero(member.ty)?);
                }
                out + "}"
            }
            _ => return self.ty(ty),
        })
    }

    pub fn constant(&self, constant: Handle<Constant>) -> Result<String, String> {
        declared(&self.constants, constant, "constant").cloned()
    }

    pub fn global(&self, global: Handle<GlobalVariable>) -> Result<(&str, &GlobalKind), String> {
        declared(&self.globals, global, "global").map(|(name, kind)| (name.as_str(), kind))
    }

    pub fn function(&self, function: Handle<Function>) -> Result<&str, String> {
        declared(&self.functions, function, "function").map(String::as_str)
    }

    /// The static an empty runtime-sized array of `element` reads as.
    pub fn zero_static(&self, element: Handle<Type>) -> Result<&str, String> {
        self.zeros
            .get(&element)
            .map(String::as_str)
            .ok_or_else(|| "a runtime-sized array of a type with no Rust counterpart".to_owned())
    }

    /// A value of type `ty` built from `parts`: a vector from scalars and
    /// smaller vectors, a matrix from its columns or its numbers, an array
    /// from its elements, a struct from its members.
    pub fn compose(&self, ty: Handle<Type>, parts: &[(String, Shape)]) -> Result<String, String> {
        // Every part's numbers, in order.
        let flat = || -> Result<Vec<String>, String> {
            let mut out = Vec::new();
            for (part_text, shape) in parts {
                match *shape {
                    Shape::Vector(size, _) => {
                        for name in XYZW.iter().take(size as usize) {
                            out.push(format!("{part_text}.{name}"));
                        }
                    }
                    _ => out.push(part_text.clone()),
                }
            }
            Ok(out)
        };
        let whole = |shape: Shape| match parts {
            [(text, only)] if *only == shape => Some(text.clone()),
            _ => None,
        };
        let listed = || {
            parts
                .iter()
                .map(|(text, _)| text.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self.shape_of(ty).0 {
            shape @ Shape::Vector(size, kind) => Ok(match whole(shape) {
                Some(text) => text,
                None => format!("{}::new({})", vec_ty(size, kind)?, flat()?.join(", ")),
            }),
            shape @ Shape::Matrix(side) => {
                if let Some(text) = whole(shape) {
                    return Ok(text);
                }
                let name = self.ty(ty)?;
                let columns = Shape::Vector(side, ScalarKind::Float);
                if parts.len() == side as usize && parts.iter().all(|(_, s)| *s == columns) {
                    return Ok(format!("{name}::from_cols({})", listed()));
                }
                let vector = vec_ty(side, ScalarKind::Float)?;
                let columns: Vec<String> = flat()?
                    .chunks(side as usize)
                    .map(|column| format!("{vector}::new({})", column.join(", ")))
                    .collect();
                Ok(format!("{name}::from_cols({})", columns.join(", ")))
            }
            Shape::Array(..) => Ok(format!("[{}]", listed())),
            Shape::Struct(_) => {
                let s = self.strukt(ty)?;
                let mut out = format!("{} {{ ", s.name);
                for (field, (text, _)) in s.fields.iter().zip(parts) {
                    let _ = write!(out, "{field}: {text}, ");
                }
                Ok(out + "}")
            }
            _ => Err(format!("a constructor of {}", self.ty(ty)?)),
        }
    }

    /// A module-scope constant expression.
    fn const_expr(&self, expr: Handle<Expression>) -> Result<String, String> {
        match self.module.global_expressions[expr] {
            Expression::Literal(l) => literal(l),
            Expression::Constant(c) => self.constant(c),
            Expression::ZeroValue(ty) => self.zero(ty),
            Expression::Compose { ty, ref components } => {
                let mut parts = Vec::new();
                for &c in components {
                    let shape = self.shape_inner(
                        self.info[c].inner_with(&self.module.types),
                        self.info[c].handle(),
                    );
                    parts.push((self.const_expr(c)?, shape.0));
                }
                self.compose(ty, &parts)
            }
            Expression::Splat { size, value } => {
                let Shape::Scalar(kind) = self
                    .shape_inner(self.info[value].inner_with(&self.module.types), None)
                    .0
                else {
                    return Err("a vector of something other than a 32-bit scalar".into());
                };
                Ok(format!(
                    "{}::splat({})",
                    vec_ty(size, kind)?,
                    self.const_expr(value)?
                ))
            }
            _ => Err("a constant expression naga did not evaluate".into()),
        }
    }

    /// The structs, each a `pub struct` of its own name.
    fn write_structs(&mut self, out: &mut String) {
        for (handle, ty) in self.module.types.iter() {
            let TypeInner::Struct { ref members, .. } = ty.inner else {
                continue;
            };
            let base = ty
                .name
                .clone()
                .unwrap_or_else(|| format!("Struct{}", handle.index()));
            let name = self.name(&base);
            let mut lifetime = false;
            let mut fields = Vec::new();
            let mut lines = Vec::new();
            let mut problem = None;
            for (i, member) in members.iter().enumerate() {
                let field =
                    names::ident(&member.name.clone().unwrap_or_else(|| format!("member{i}")));
                let ty = match self.module.types[member.ty].inner {
                    TypeInner::Array {
                        base,
                        size: ArraySize::Dynamic,
                        ..
                    } => {
                        lifetime = true;
                        self.ty(base).map(|t| format!("&'a [{t}]"))
                    }
                    _ => self.ty(member.ty),
                };
                match ty {
                    Ok(ty) => lines.push(format!("    pub {field}: {ty},\n")),
                    Err(e) => problem = Some(format!("struct {base}: member {field} is {e}")),
                }
                fields.push(field);
            }
            if let Some(problem) = problem {
                self.notes.push(problem.clone());
                self.structs.insert(handle, Err(problem));
                continue;
            }
            let generics = if lifetime { "<'a>" } else { "" };
            let _ = write!(
                out,
                "{}#[derive(Clone, Copy, Debug, PartialEq)]\npub struct {name}{generics} {{\n{}}}\n\n",
                self.allow(),
                lines.concat()
            );
            self.structs.insert(
                handle,
                Ok(StructInfo {
                    name: name.clone(),
                    fields,
                    lifetime,
                }),
            );
            // Its default is WGSL's zero value, written out: a derived one
            // would make a matrix the identity, and stops at arrays of 32.
            if let Ok(zero) = self.zero(handle) {
                let elided = if lifetime { "<'_>" } else { "" };
                let _ = write!(
                    out,
                    "{}impl Default for {name}{elided} {{\n    fn default() -> Self {{\n        {zero}\n    }}\n}}\n\n",
                    self.allow()
                );
            }
        }
    }

    /// How a value of type `ty` is read from `words`, the words of a GPU
    /// buffer, starting at word `at`: every member at the offset WGSL's
    /// layout gives it.
    fn read(&self, ty: Handle<Type>, at: u32) -> Result<String, String> {
        let scalar = |kind: ScalarKind, at: u32| match kind {
            ScalarKind::Float => Ok(format!("f32::from_bits(wgsl_rt::word(words, {at}))")),
            ScalarKind::Sint => Ok(format!("(wgsl_rt::word(words, {at}) as i32)")),
            ScalarKind::Uint => Ok(format!("wgsl_rt::word(words, {at})")),
            other => Err(format!("{other:?} in a buffer")),
        };
        let vector = |size: VectorSize, kind: ScalarKind, at: u32| -> Result<String, String> {
            let parts: Result<Vec<String>, String> =
                (0..size as u32).map(|i| scalar(kind, at + i)).collect();
            Ok(format!(
                "{}::new({})",
                vec_ty(size, kind)?,
                parts?.join(", ")
            ))
        };
        match self.module.types[ty].inner {
            TypeInner::Scalar(s) => {
                scalar_ty(s)?;
                scalar(s.kind, at)
            }
            TypeInner::Vector { size, scalar: s } => {
                scalar_ty(s)?;
                vector(size, s.kind, at)
            }
            TypeInner::Matrix { columns, rows, .. } => {
                let name = self.ty(ty)?;
                // A column of three is padded to four words.
                let stride = if rows == VectorSize::Bi { 2 } else { 4 };
                let parts: Result<Vec<String>, String> = (0..columns as u32)
                    .map(|i| vector(rows, ScalarKind::Float, at + i * stride))
                    .collect();
                Ok(format!("{name}::from_cols({})", parts?.join(", ")))
            }
            TypeInner::Array {
                base,
                size: ArraySize::Constant(_),
                stride,
            } => Ok(format!(
                "core::array::from_fn(|wgsl_i| {{ let words = wgsl_rt::tail(words, {at} + wgsl_i * {}); {} }})",
                stride / 4,
                self.read(base, 0)?
            )),
            TypeInner::Struct { .. } => {
                let s = self.strukt(ty)?;
                if s.lifetime {
                    return Err("a struct ending in a runtime-sized array".into());
                }
                Ok(format!(
                    "{}::from_words(wgsl_rt::tail(words, {at}))",
                    s.name
                ))
            }
            _ => Err(self
                .ty(ty)
                .err()
                .unwrap_or_else(|| "a type with no layout".into())),
        }
    }

    /// `WORDS` and `from_words` for every struct a uniform or storage
    /// variable holds, however deep.
    fn write_layouts(&mut self, out: &mut String) {
        let mut reached = HashSet::new();
        let mut pending: Vec<Handle<Type>> = self
            .module
            .global_variables
            .iter()
            .filter(|(_, v)| {
                matches!(
                    v.space,
                    AddressSpace::Uniform | AddressSpace::Storage { .. }
                )
            })
            .map(|(_, v)| v.ty)
            .collect();
        while let Some(ty) = pending.pop() {
            if !reached.insert(ty) {
                continue;
            }
            match self.module.types[ty].inner {
                TypeInner::Array { base, .. } => pending.push(base),
                TypeInner::Struct { ref members, .. } => {
                    pending.extend(members.iter().map(|m| m.ty))
                }
                _ => {}
            }
        }
        for (handle, ty) in self.module.types.iter() {
            let TypeInner::Struct { ref members, span } = ty.inner else {
                continue;
            };
            let Ok(s) = self.strukt(handle) else { continue };
            if !reached.contains(&handle) || s.lifetime {
                continue;
            }
            let mut body = String::new();
            let mut problem = None;
            for (field, member) in s.fields.iter().zip(members) {
                match self.read(member.ty, member.offset / 4) {
                    Ok(read) => {
                        let _ = writeln!(body, "            {field}: {read},");
                    }
                    Err(e) => {
                        problem = Some(format!("{}::from_words: member {field} is {e}", s.name))
                    }
                }
            }
            if let Some(problem) = problem {
                self.notes.push(problem);
                continue;
            }
            let _ = write!(
                out,
                "{}impl {} {{\n    /// The words it takes in a buffer.\n    pub const WORDS: usize = {};\n\n    \
                 /// Read from a buffer's words as the GPU lays them out; words\n    /// missing read as 0.\n    \
                 pub fn from_words(words: &[u32]) -> Self {{\n        Self {{\n{body}        }}\n    }}\n}}\n\n",
                self.allow(),
                s.name,
                span / 4
            );
        }
    }

    /// The module's constants, each a `pub const` of its own name.
    fn write_constants(&mut self, out: &mut String) {
        for (handle, constant) in self.module.constants.iter() {
            let base = constant
                .name
                .clone()
                .unwrap_or_else(|| format!("CONST_{}", handle.index()));
            let written = self
                .ty(constant.ty)
                .and_then(|ty| Ok((ty, self.const_expr(constant.init)?)));
            match written {
                Ok((ty, init)) => {
                    let name = self.name(&base);
                    let _ = writeln!(out, "{}pub const {name}: {ty} = {init};", self.allow());
                    self.constants.insert(handle, Ok(name));
                }
                Err(e) => {
                    let problem = format!("const {base}: {e}");
                    self.notes.push(problem.clone());
                    self.constants.insert(handle, Err(problem));
                }
            }
        }
        out.push('\n');
    }

    /// The module's variables: the private ones as statics, the uniform
    /// and storage ones as the fields of `Globals`.
    fn write_globals(&mut self, out: &mut String) {
        // What an empty runtime-sized array reads as.
        for (handle, ty) in self.module.types.iter() {
            let TypeInner::Array {
                base,
                size: ArraySize::Dynamic,
                ..
            } = ty.inner
            else {
                continue;
            };
            if self.zeros.contains_key(&base) {
                continue;
            }
            if let (Ok(element), Ok(zero)) = (self.ty(base), self.zero(base)) {
                let name = self.name(&format!("ZERO_{}", handle.index()));
                let _ = writeln!(out, "{}static {name}: {element} = {zero};", self.allow());
                self.zeros.insert(base, name);
            }
        }
        let mut fields = String::new();
        let mut readers = String::new();
        for (handle, var) in self.module.global_variables.iter() {
            let base = var
                .name
                .clone()
                .unwrap_or_else(|| format!("global_{}", handle.index()));
            let written: Result<(String, GlobalKind), String> = match var.space {
                AddressSpace::Uniform | AddressSpace::Storage { .. } => {
                    match self.module.types[var.ty].inner {
                        TypeInner::Array { base: element, size: ArraySize::Dynamic, stride } => {
                            self.ty(element).and_then(|ty| {
                                self.zero_static(element)?;
                                let name = self.name(&base);
                                let _ = writeln!(fields, "    pub {name}: &'a [{ty}],");
                                if stride >= 4 && let Ok(read) = self.read(element, 0) {
                                    let reader = self.name(&format!("{base}_from_words"));
                                    let _ = write!(
                                        readers,
                                        "/// `{base}`'s elements, read from its buffer's words as the GPU lays\n\
                                         /// them out ({} words each).\n{}pub fn {reader}(words: &[u32]) -> std::vec::Vec<{ty}> {{\n    \
                                         words.chunks_exact({}).map(|words| {read}).collect()\n}}\n\n",
                                        stride / 4,
                                        self.allow(),
                                        stride / 4
                                    );
                                }
                                Ok((name, GlobalKind::Slice))
                            })
                        }
                        _ => self.ty(var.ty).map(|ty| {
                            let name = self.name(&base);
                            let _ = writeln!(fields, "    pub {name}: &'a {ty},");
                            (name, GlobalKind::Resource)
                        }),
                    }
                }
                AddressSpace::Private => self.ty(var.ty).and_then(|ty| {
                    let init = match var.init {
                        Some(init) => self.const_expr(init)?,
                        None => self.zero(var.ty)?,
                    };
                    let name = self.name(&base);
                    let _ = writeln!(out, "{}pub static {name}: {ty} = {init};", self.allow());
                    Ok((name, GlobalKind::Private))
                }),
                AddressSpace::Handle => Err("a texture or sampler".into()),
                other => Err(format!("in the address space {other:?}")),
            };
            let written = written.map_err(|e| format!("var {base}: {e}"));
            if let Err(e) = &written {
                self.notes.push(e.clone());
            }
            self.globals.insert(handle, written);
        }
        let (derive, marker) = if fields.is_empty() {
            // With nothing to hold it still takes its lifetime, and can be
            // made from nothing.
            (
                "#[derive(Clone, Copy, Debug, Default)]",
                "    pub none: core::marker::PhantomData<&'a ()>,\n",
            )
        } else {
            ("#[derive(Clone, Copy, Debug)]", "")
        };
        let _ = write!(
            out,
            "\n/// The module's uniform and storage variables, as every function reads\n/// them.\n\
             {}{derive}\npub struct Globals<'a> {{\n{fields}{marker}}}\n\n{readers}",
            self.allow()
        );
    }

    fn write_functions(&mut self, out: &mut String) {
        for (handle, function) in self.module.functions.iter() {
            let base = function
                .name
                .clone()
                .unwrap_or_else(|| format!("function_{}", handle.index()));
            let name = self.name(&base);
            let written =
                func::write(self, handle, function, &name).map_err(|e| format!("fn {base}: {e}"));
            match written {
                Ok(text) => {
                    out.push_str(&text);
                    self.functions.insert(handle, Ok(name));
                }
                Err(e) => {
                    self.notes.push(e.clone());
                    self.functions
                        .insert(handle, Err(format!("it calls {base}, which was left out")));
                }
            }
        }
    }

    fn run(mut self) -> Result<String, String> {
        let mut out = String::from(
            "// Written by wgsl2rs from WGSL: do not edit. Every function takes the\n\
             // module's globals first, whether it reads them or not.\n\n",
        );
        out.push_str(self.allow());
        out.push_str(include_str!("wgsl_rt.rs"));
        out.push('\n');
        self.write_structs(&mut out);
        self.write_layouts(&mut out);
        self.write_constants(&mut out);
        self.write_globals(&mut out);
        self.write_functions(&mut out);
        let fatal = self.fatal.take();
        if !fatal.is_empty() {
            return Err(fatal.join("\n"));
        }
        if self.opts.strict && !self.notes.is_empty() {
            return Err(format!("left out:\n{}", self.notes.join("\n")));
        }
        for entry in &self.module.entry_points {
            self.notes.push(format!(
                "fn {}: an entry point ({:?})",
                entry.name, entry.stage
            ));
        }
        if !self.notes.is_empty() {
            out.push_str("// Left out:\n");
            for note in &self.notes {
                for line in note.lines() {
                    let _ = writeln!(out, "// - {line}");
                }
            }
        }
        Ok(out)
    }
}
