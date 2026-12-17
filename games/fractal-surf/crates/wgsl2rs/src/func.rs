//! One function's body.
//!
//! naga's IR says exactly when each expression is evaluated (`Emit`), so
//! every one is written as a `let` of its own at that point, and later uses
//! name it. That keeps WGSL's order of reads and writes without reasoning
//! about which expressions could be folded into which. Pointers are the
//! exception: they are never values here, only places, written out where
//! they are read or stored through.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use naga::valid::FunctionInfo;
use naga::{
    AddressSpace, ArraySize, BinaryOperator, Block, Expression, Function, Handle, LocalVariable,
    MathFunction, RelationalFunction, ScalarKind, Statement, SwitchValue, TypeInner, UnaryOperator,
};

use super::{AXES, Gen, GlobalKind, Shape, XYZW, literal, names, part, vec_ty};

/// What a `break` or `continue` leaves.
enum Target {
    /// A loop by its number; `body` if its body is a labelled block, which
    /// `continue` leaves to reach the loop's `continuing` part.
    Loop {
        label: usize,
        body: bool,
    },
    Switch {
        label: usize,
    },
}

struct FnGen<'a> {
    m: &'a Gen<'a>,
    fun: &'a Function,
    info: &'a FunctionInfo,
    name: &'a str,
    args: Vec<String>,
    locals: HashMap<Handle<LocalVariable>, String>,
    /// Expressions held in a `let` that is in scope.
    baked: HashSet<Handle<Expression>>,
    /// Expressions ever held in a `let`.
    emitted: HashSet<Handle<Expression>>,
    /// The `let`s in scope, innermost last.
    scope: Vec<Handle<Expression>>,
    targets: Vec<Target>,
    labels: usize,
    depth: usize,
    out: String,
}

/// `f` applied to its arguments a component at a time: once if they are all
/// scalars, else for each component of the vectors among them (a scalar
/// among vectors is used whole each time), gathered into a vector of
/// `result`'s kind.
fn cw<const N: usize>(
    result: Shape,
    args: [(&str, Shape); N],
    f: impl Fn([&str; N]) -> String,
) -> Result<String, String> {
    let size = args.iter().find_map(|(_, shape)| match shape {
        Shape::Vector(size, _) => Some(*size),
        _ => None,
    });
    let Some(size) = size else {
        return Ok(f(args.map(|(text, _)| text)));
    };
    let Shape::Vector(_, kind) = result else {
        return Err("an operation on vectors whose result is not a vector".into());
    };
    let mut parts = Vec::new();
    for name in XYZW.iter().take(size as usize) {
        let each: [String; N] = args.map(|(text, shape)| match shape {
            Shape::Vector(..) => format!("{text}.{name}"),
            _ => text.to_owned(),
        });
        parts.push(f(each.each_ref().map(String::as_str)));
    }
    Ok(format!(
        "{}::new({})",
        vec_ty(size, kind)?,
        parts.join(", ")
    ))
}

/// The scalar kind of a scalar or a vector.
fn kind_of(shape: Shape) -> Result<ScalarKind, String> {
    match shape {
        Shape::Scalar(kind) | Shape::Vector(_, kind) => Ok(kind),
        Shape::Matrix(_) => Ok(ScalarKind::Float),
        _ => Err("an operation on something other than numbers".into()),
    }
}

/// An expression naga has that Rust is not written for, in WGSL's words.
fn unsupported(expr: &Expression) -> String {
    match expr {
        Expression::ImageSample { .. } => "textureSample".into(),
        Expression::ImageLoad { .. } => "textureLoad".into(),
        Expression::ImageQuery { .. } => "a texture query".into(),
        Expression::Derivative { .. } => "a derivative (dpdx, dpdy, fwidth)".into(),
        Expression::Override(_) => "an override".into(),
        Expression::AtomicResult { .. } => "an atomic operation".into(),
        other => {
            let text = format!("{other:?}");
            let end = text
                .find(|c: char| !c.is_alphanumeric())
                .unwrap_or(text.len());
            format!("the expression {}", text.get(..end).unwrap_or("?"))
        }
    }
}

/// Whether `block` has a `continue` for the loop it is the body of.
fn continues(block: &Block) -> bool {
    block.iter().any(|statement| match statement {
        Statement::Continue => true,
        Statement::Block(inner) => continues(inner),
        Statement::If { accept, reject, .. } => continues(accept) || continues(reject),
        Statement::Switch { cases, .. } => cases.iter().any(|case| continues(&case.body)),
        _ => false,
    })
}

/// One scalar converted (`width` given) or reinterpreted (`bitcast`).
fn cast(x: &str, from: ScalarKind, to: ScalarKind, convert: bool) -> Result<String, String> {
    use ScalarKind::{Bool, Float, Sint, Uint};
    Ok(match (from, to, convert) {
        (a, b, _) if a == b => x.to_owned(),
        // Rust's `as` saturates a float out of an integer's range, as
        // WGSL's conversion does, and wraps between the integers.
        (Float | Uint | Bool, Sint, true) | (Uint, Sint, false) => format!("({x} as i32)"),
        (Float | Sint | Bool, Uint, true) | (Sint, Uint, false) => format!("({x} as u32)"),
        (Sint | Uint, Float, true) => format!("({x} as f32)"),
        (Bool, Float, true) => format!("(if {x} {{ 1.0f32 }} else {{ 0.0f32 }})"),
        (Float, Bool, true) => format!("({x} != 0.0f32)"),
        (Sint | Uint, Bool, true) => format!("({x} != 0)"),
        (Float, Uint, false) => format!("{x}.to_bits()"),
        (Float, Sint, false) => format!("({x}.to_bits() as i32)"),
        (Uint, Float, false) => format!("f32::from_bits({x})"),
        (Sint, Float, false) => format!("f32::from_bits({x} as u32)"),
        (a, b, _) => return Err(format!("a cast from {a:?} to {b:?}")),
    })
}

impl FnGen<'_> {
    fn shape(&self, expr: Handle<Expression>) -> (Shape, bool) {
        let ty = &self.info[expr].ty;
        self.m
            .shape_inner(ty.inner_with(&self.m.module.types), ty.handle())
    }

    /// A name no argument, local or module item has.
    fn fresh(&self, base: &str, used: &mut HashSet<String>) -> String {
        let mut name = names::ident(base);
        while self.m.is_taken(&name) || used.contains(&name) || names::is_temporary(&name) {
            name.push('_');
        }
        used.insert(name.clone());
        name
    }

    fn line(&mut self, text: &str) {
        for _ in 0..self.depth {
            self.out.push_str("    ");
        }
        self.out.push_str(text);
        self.out.push('\n');
    }

    /// An expression's value where it is used: its `let`, or itself if it
    /// never needed one (a literal, a constant, an argument).
    fn expr(&self, expr: Handle<Expression>) -> Result<String, String> {
        if self.baked.contains(&expr) {
            return Ok(format!("_e{}", expr.index()));
        }
        if self.emitted.contains(&expr) {
            return Err(
                "a value from a loop's body used in its `continuing` part, in a loop \
                        with `continue`"
                    .into(),
            );
        }
        self.render(expr)
    }

    fn pair(&self, expr: Handle<Expression>) -> Result<(String, Shape), String> {
        Ok((self.expr(expr)?, self.shape(expr).0))
    }

    /// An expression written out.
    fn render(&self, expr: Handle<Expression>) -> Result<String, String> {
        let (shape, pointer) = self.shape(expr);
        let pointer_as_value = || Err("a pointer used as a value".to_owned());
        match self.fun.expressions[expr] {
            Expression::Literal(l) => literal(l),
            Expression::Constant(c) => self.m.constant(c),
            Expression::ZeroValue(ty) => self.m.zero(ty),
            Expression::Compose { ty, ref components } => {
                let parts: Result<Vec<_>, String> =
                    components.iter().map(|&c| self.pair(c)).collect();
                self.m.compose(ty, &parts?)
            }
            Expression::Splat { size, value } => Ok(format!(
                "{}::splat({})",
                vec_ty(size, kind_of(shape)?)?,
                self.expr(value)?
            )),
            Expression::Swizzle {
                size,
                vector,
                pattern,
            } => {
                let v = self.expr(vector)?;
                let parts: Result<Vec<String>, String> = pattern
                    .iter()
                    .take(size as usize)
                    .map(|&c| Ok(format!("{v}.{}", part(&XYZW, c as usize)?)))
                    .collect();
                Ok(format!(
                    "{}::new({})",
                    vec_ty(size, kind_of(shape)?)?,
                    parts?.join(", ")
                ))
            }
            Expression::FunctionArgument(_) if pointer => pointer_as_value(),
            Expression::FunctionArgument(i) => self
                .args
                .get(i as usize)
                .cloned()
                .ok_or_else(|| "an argument that was not declared".to_owned()),
            Expression::Load { pointer } => self.place(pointer, false),
            Expression::Access { .. } | Expression::AccessIndex { .. } if pointer => {
                pointer_as_value()
            }
            Expression::Access { base, index } => {
                let (b, i) = (self.expr(base)?, self.expr(index)?);
                match self.shape(base).0 {
                    Shape::Array(_, ArraySize::Constant(n)) => {
                        Ok(format!("{b}[wgsl_rt::ix({i}, {n})]"))
                    }
                    Shape::Vector(size, ScalarKind::Bool) => {
                        let n = size as usize;
                        Ok(format!("<[bool; {n}]>::from({b})[wgsl_rt::ix({i}, {n})]"))
                    }
                    Shape::Vector(size, _) => {
                        Ok(format!("{b}[wgsl_rt::ix({i}, {})]", size as usize))
                    }
                    Shape::Matrix(side) => {
                        Ok(format!("{b}.col(wgsl_rt::ix({i}, {}))", side as usize))
                    }
                    _ => {
                        Err("an index into something other than an array, vector or matrix".into())
                    }
                }
            }
            Expression::AccessIndex { base, index } => {
                let b = self.expr(base)?;
                self.member(&b, self.shape(base).0, index)
            }
            Expression::Unary { op, expr: inner } => {
                let (x, shape_x) = self.pair(inner)?;
                match (op, kind_of(shape_x)?) {
                    (UnaryOperator::Negate, ScalarKind::Float) => Ok(format!("(-{x})")),
                    (UnaryOperator::Negate, _) => cw(shape, [(x.as_str(), shape_x)], |[x]| {
                        format!("{x}.wrapping_neg()")
                    }),
                    _ => cw(shape, [(x.as_str(), shape_x)], |[x]| format!("(!{x})")),
                }
            }
            Expression::Binary { op, left, right } => self.binary(shape, op, left, right),
            Expression::Select {
                condition,
                accept,
                reject,
            } => {
                let (c, shape_c) = self.pair(condition)?;
                let (a, shape_a) = self.pair(accept)?;
                let (r, shape_r) = self.pair(reject)?;
                if matches!(shape_c, Shape::Scalar(_)) {
                    return Ok(format!("(if {c} {{ {a} }} else {{ {r} }})"));
                }
                cw(
                    shape,
                    [
                        (c.as_str(), shape_c),
                        (a.as_str(), shape_a),
                        (r.as_str(), shape_r),
                    ],
                    |[c, a, r]| format!("(if {c} {{ {a} }} else {{ {r} }})"),
                )
            }
            Expression::Relational { fun, argument } => {
                let (x, shape_x) = self.pair(argument)?;
                match (fun, shape_x) {
                    (RelationalFunction::All | RelationalFunction::Any, Shape::Scalar(_)) => Ok(x),
                    (RelationalFunction::All, _) => Ok(format!("{x}.all()")),
                    (RelationalFunction::Any, _) => Ok(format!("{x}.any()")),
                    (RelationalFunction::IsNan, _) => cw(shape, [(x.as_str(), shape_x)], |[x]| {
                        format!("{x}.is_nan()")
                    }),
                    (RelationalFunction::IsInf, _) => cw(shape, [(x.as_str(), shape_x)], |[x]| {
                        format!("{x}.is_infinite()")
                    }),
                }
            }
            Expression::Math {
                fun,
                arg,
                arg1,
                arg2,
                arg3,
            } => self.math(expr, fun, [Some(arg), arg1, arg2, arg3]),
            Expression::As {
                expr: inner,
                kind,
                convert,
            } => {
                let (x, shape_x) = self.pair(inner)?;
                if matches!(shape_x, Shape::Matrix(_)) && kind == ScalarKind::Float {
                    return Ok(x);
                }
                if convert.is_some_and(|width| width != 4 && kind != ScalarKind::Bool) {
                    return Err("a conversion to a scalar that is not 32 bits wide".into());
                }
                let from = kind_of(shape_x)?;
                // Every component is written before any error is looked at.
                let failed = std::cell::RefCell::new(None);
                let out = cw(shape, [(x.as_str(), shape_x)], |[x]| {
                    cast(x, from, kind, convert.is_some()).unwrap_or_else(|e| {
                        *failed.borrow_mut() = Some(e);
                        String::new()
                    })
                })?;
                failed.take().map_or(Ok(out), Err)
            }
            Expression::ArrayLength(array) => {
                Ok(format!("({}.len() as u32)", self.place(array, false)?))
            }
            Expression::CallResult(_) => Err("a call's result read before the call".into()),
            Expression::GlobalVariable(_) | Expression::LocalVariable(_) => pointer_as_value(),
            ref other => Err(unsupported(other)),
        }
    }

    /// Member, component, column or element `index` of the value or place
    /// `base`, which is known when the WGSL is compiled.
    fn member(&self, base: &str, shape: Shape, index: u32) -> Result<String, String> {
        match shape {
            Shape::Struct(ty) => {
                let field = self.m.strukt(ty)?.fields.get(index as usize);
                let field = field.ok_or_else(|| "a member that was not declared".to_owned())?;
                Ok(format!("{base}.{field}"))
            }
            Shape::Vector(..) => Ok(format!("{base}.{}", part(&XYZW, index as usize)?)),
            Shape::Matrix(_) => Ok(format!("{base}.{}", part(&AXES, index as usize)?)),
            // In range, or naga would not have validated it.
            Shape::Array(_, ArraySize::Constant(_)) => Ok(format!("{base}[{index}]")),
            Shape::Array(element, _) => Ok(format!(
                "(*wgsl_rt::at({base}, {index}u32, &{}))",
                self.m.zero_static(element)?
            )),
            _ => Err("a member of something other than a struct, vector, matrix or array".into()),
        }
    }

    /// What a pointer points at, as a Rust place: to read from, or with
    /// `write` to assign to or lend out as `&mut`.
    fn place(&self, pointer: Handle<Expression>, write: bool) -> Result<String, String> {
        match self.fun.expressions[pointer] {
            Expression::LocalVariable(local) => self
                .locals
                .get(&local)
                .cloned()
                .ok_or_else(|| "a local that was not declared".to_owned()),
            Expression::FunctionArgument(i) => self
                .args
                .get(i as usize)
                .map(|name| format!("(*{name})"))
                .ok_or_else(|| "an argument that was not declared".to_owned()),
            Expression::GlobalVariable(global) => {
                let (name, kind) = self.m.global(global)?;
                match kind {
                    GlobalKind::Private if write => {
                        let problem = format!(
                            "fn {}: writes the private variable `{name}`, or passes a pointer to \
                             it (a `var<private>` can only be translated if it is never written)",
                            self.name
                        );
                        self.m.fatal.borrow_mut().push(problem.clone());
                        Err(problem)
                    }
                    GlobalKind::Private => Ok(name.to_owned()),
                    _ if write => Err(format!(
                        "a write to, or a pointer passed to, the global `{name}`"
                    )),
                    GlobalKind::Resource => Ok(format!("(*g.{name})")),
                    GlobalKind::Slice => Ok(format!("g.{name}")),
                }
            }
            Expression::AccessIndex { base, index } => {
                let b = self.place(base, write)?;
                self.member(&b, self.shape(base).0, index)
            }
            Expression::Access { base, index } => {
                let (b, i) = (self.place(base, write)?, self.expr(index)?);
                match self.shape(base).0 {
                    Shape::Array(_, ArraySize::Constant(n)) => {
                        Ok(format!("{b}[wgsl_rt::ix({i}, {n})]"))
                    }
                    Shape::Array(element, _) => Ok(format!(
                        "(*wgsl_rt::at({b}, {i}, &{}))",
                        self.m.zero_static(element)?
                    )),
                    Shape::Vector(_, ScalarKind::Bool) => {
                        Err("a vector of bool indexed by a variable, through a pointer".into())
                    }
                    Shape::Vector(size, _) => {
                        Ok(format!("{b}[wgsl_rt::ix({i}, {})]", size as usize))
                    }
                    Shape::Matrix(side) if write => Ok(format!(
                        "(*{b}.col_mut(wgsl_rt::ix({i}, {})))",
                        side as usize
                    )),
                    Shape::Matrix(side) => {
                        Ok(format!("{b}.col(wgsl_rt::ix({i}, {}))", side as usize))
                    }
                    _ => {
                        Err("an index into something other than an array, vector or matrix".into())
                    }
                }
            }
            _ => Err(
                "a pointer to something other than a variable, parameter, member or element".into(),
            ),
        }
    }

    fn binary(
        &self,
        result: Shape,
        op: BinaryOperator,
        left: Handle<Expression>,
        right: Handle<Expression>,
    ) -> Result<String, String> {
        use BinaryOperator as B;
        let (l, shape_l) = self.pair(left)?;
        let (r, shape_r) = self.pair(right)?;
        let both = [(l.as_str(), shape_l), (r.as_str(), shape_r)];
        let infix = |symbol: &str| cw(result, both, |[a, b]| format!("({a} {symbol} {b})"));
        let method = |name: &str| cw(result, both, |[a, b]| format!("{a}.{name}({b})"));
        if matches!(shape_l, Shape::Matrix(_)) || matches!(shape_r, Shape::Matrix(_)) {
            return match (op, shape_l, shape_r) {
                // A row vector times a matrix.
                (B::Multiply, Shape::Vector(..), _) => Ok(format!("({r}.transpose() * {l})")),
                (B::Multiply, _, _) => Ok(format!("({l} * {r})")),
                (B::Add, Shape::Matrix(_), Shape::Matrix(_)) => Ok(format!("({l} + {r})")),
                (B::Subtract, Shape::Matrix(_), Shape::Matrix(_)) => Ok(format!("({l} - {r})")),
                _ => Err(format!("the operator {op:?} on a matrix")),
            };
        }
        let kind = kind_of(shape_l)?;
        let float = kind == ScalarKind::Float;
        let int = if kind == ScalarKind::Sint {
            "i32"
        } else {
            "u32"
        };
        match op {
            // glam's own operators where it has them; a scalar less or
            // over a vector goes a component at a time.
            B::Add | B::Subtract | B::Multiply | B::Divide if float => {
                let symbol = match op {
                    B::Add => "+",
                    B::Subtract => "-",
                    B::Multiply => "*",
                    _ => "/",
                };
                let glam_has = match (shape_l, shape_r) {
                    (Shape::Vector(..), Shape::Scalar(_)) => true,
                    (Shape::Scalar(_), Shape::Vector(..)) => op == B::Multiply,
                    _ => shape_l == shape_r,
                };
                if glam_has {
                    Ok(format!("({l} {symbol} {r})"))
                } else {
                    infix(symbol)
                }
            }
            // Rust's `%` on floats is WGSL's: the remainder of a division
            // rounded toward zero. (glam's on vectors is not.)
            B::Modulo if float => infix("%"),
            B::Add => method("wrapping_add"),
            B::Subtract => method("wrapping_sub"),
            B::Multiply => method("wrapping_mul"),
            B::Divide => cw(result, both, |[a, b]| {
                format!("wgsl_rt::div_{int}({a}, {b})")
            }),
            B::Modulo => cw(result, both, |[a, b]| {
                format!("wgsl_rt::rem_{int}({a}, {b})")
            }),
            B::Equal => infix("=="),
            B::NotEqual => infix("!="),
            B::Less => infix("<"),
            B::LessEqual => infix("<="),
            B::Greater => infix(">"),
            B::GreaterEqual => infix(">="),
            B::And => infix("&"),
            B::ExclusiveOr => infix("^"),
            B::InclusiveOr => infix("|"),
            B::LogicalAnd => infix("&&"),
            B::LogicalOr => infix("||"),
            // The shift's count is taken modulo the width.
            B::ShiftLeft => method("wrapping_shl"),
            B::ShiftRight => method("wrapping_shr"),
        }
    }

    fn math(
        &self,
        expr: Handle<Expression>,
        fun: MathFunction,
        args: [Option<Handle<Expression>>; 4],
    ) -> Result<String, String> {
        use MathFunction as M;
        let result = self.shape(expr).0;
        let [a, b, c, d] = args.map(|arg| arg.map(|arg| self.pair(arg)).transpose());
        let need = |arg: Result<Option<(String, Shape)>, String>| {
            arg.and_then(|arg| arg.ok_or_else(|| format!("{fun:?} with too few arguments")))
        };
        let (a, shape_a) = need(a)?;
        let a = a.as_str();
        let kind = kind_of(shape_a)?;
        let float = kind == ScalarKind::Float;
        let signed = kind == ScalarKind::Sint;
        let int = if signed { "i32" } else { "u32" };
        // The forms by how many arguments they take; each is written a
        // component at a time for vectors.
        let one = |f: &dyn Fn(&str) -> String| cw(result, [(a, shape_a)], |[x]| f(x));
        let method = |name: &str| one(&|x| format!("{x}.{name}()"));
        let two = |f: &dyn Fn(&str, &str) -> String| {
            let (b, shape_b) = need(b.clone())?;
            cw(result, [(a, shape_a), (b.as_str(), shape_b)], |[x, y]| {
                f(x, y)
            })
        };
        let three = |f: &dyn Fn(&str, &str, &str) -> String| {
            let ((b, shape_b), (c, shape_c)) = (need(b.clone())?, need(c.clone())?);
            cw(
                result,
                [(a, shape_a), (b.as_str(), shape_b), (c.as_str(), shape_c)],
                |[x, y, z]| f(x, y, z),
            )
        };
        // A count of bits, which Rust gives as `u32` whatever was counted.
        let count = |name: &str| {
            one(&|x| {
                if signed {
                    format!("({x}.{name}() as i32)")
                } else {
                    format!("{x}.{name}()")
                }
            })
        };
        let vector = |what: &str| match shape_a {
            Shape::Vector(size, _) => Ok(size),
            _ => Err(format!("{what} of something other than a vector")),
        };
        match fun {
            M::Abs if float => method("abs"),
            M::Abs if signed => method("wrapping_abs"),
            M::Abs => Ok(a.to_owned()),
            M::Min if float => two(&|x, y| format!("wgsl_rt::min({x}, {y})")),
            M::Max if float => two(&|x, y| format!("wgsl_rt::max({x}, {y})")),
            M::Min => two(&|x, y| format!("{x}.min({y})")),
            M::Max => two(&|x, y| format!("{x}.max({y})")),
            M::Clamp if float => three(&|x, y, z| format!("wgsl_rt::clamp({x}, {y}, {z})")),
            M::Clamp => three(&|x, y, z| format!("{x}.max({y}).min({z})")),
            M::Saturate => one(&|x| format!("wgsl_rt::clamp({x}, 0.0f32, 1.0f32)")),
            M::Cos => method("cos"),
            M::Cosh => method("cosh"),
            M::Sin => method("sin"),
            M::Sinh => method("sinh"),
            M::Tan => method("tan"),
            M::Tanh => method("tanh"),
            M::Acos => method("acos"),
            M::Asin => method("asin"),
            M::Atan => method("atan"),
            M::Atan2 => two(&|y, x| format!("{y}.atan2({x})")),
            M::Asinh => method("asinh"),
            M::Acosh => method("acosh"),
            M::Atanh => method("atanh"),
            M::Radians => method("to_radians"),
            M::Degrees => method("to_degrees"),
            M::Ceil => method("ceil"),
            M::Floor => method("floor"),
            M::Round => method("round_ties_even"),
            M::Fract => one(&|x| format!("wgsl_rt::fract({x})")),
            M::Trunc => method("trunc"),
            M::Exp => method("exp"),
            M::Exp2 => method("exp2"),
            M::Log => method("ln"),
            M::Log2 => method("log2"),
            M::Pow => two(&|x, y| format!("{x}.powf({y})")),
            M::Sqrt => method("sqrt"),
            M::InverseSqrt => one(&|x| format!("wgsl_rt::inverse_sqrt({x})")),
            M::Sign if float => one(&|x| format!("wgsl_rt::sign({x})")),
            M::Sign => method("signum"),
            // Not fused: WGSL allows either, and a fused multiply-add is a
            // library call on a CPU without the instruction.
            M::Fma => three(&|x, y, z| format!("({x} * {y} + {z})")),
            M::Mix => three(&|x, y, t| format!("wgsl_rt::mix({x}, {y}, {t})")),
            M::Step => two(&|edge, x| format!("wgsl_rt::step({edge}, {x})")),
            M::SmoothStep => {
                three(&|low, high, x| format!("wgsl_rt::smoothstep({low}, {high}, {x})"))
            }
            M::Ldexp => two(&|x, e| format!("wgsl_rt::ldexp({x}, {e})")),
            M::Dot => {
                let (b, _) = need(b)?;
                let size = vector("dot")?;
                if float {
                    return Ok(format!("{a}.dot({b})"));
                }
                Ok(XYZW
                    .iter()
                    .take(size as usize)
                    .map(|name| format!("{a}.{name}.wrapping_mul({b}.{name})"))
                    .reduce(|sum, term| format!("{sum}.wrapping_add({term})"))
                    .unwrap_or_default())
            }
            M::Cross => Ok(format!("{a}.cross({})", need(b)?.0)),
            M::Length if matches!(shape_a, Shape::Scalar(_)) => method("abs"),
            M::Length => Ok(format!("{a}.length()")),
            M::Distance if matches!(shape_a, Shape::Scalar(_)) => {
                Ok(format!("({a} - {}).abs()", need(b)?.0))
            }
            M::Distance => Ok(format!("({a} - {}).length()", need(b)?.0)),
            M::Normalize => Ok(format!("({a} / {a}.length())")),
            M::FaceForward => {
                let (b, c) = (need(b)?.0, need(c)?.0);
                Ok(format!(
                    "(if {b}.dot({c}) < 0.0f32 {{ {a} }} else {{ -{a} }})"
                ))
            }
            M::Reflect => {
                let n = need(b)?.0;
                Ok(format!("({a} - {n} * (2.0f32 * {n}.dot({a})))"))
            }
            M::Refract => {
                let (n, eta) = (need(b)?.0, need(c)?.0);
                let zero = format!("{}::ZERO", vec_ty(vector("refract")?, kind)?);
                let k = format!("wgsl_rt::refract_k({eta}, {n}.dot({a}))");
                Ok(format!(
                    "(if {k} < 0.0f32 {{ {zero} }} else {{ {a} * {eta} - {n} * ({eta} * {n}.dot({a}) + {k}.sqrt()) }})"
                ))
            }
            M::Transpose => Ok(format!("{a}.transpose()")),
            M::Determinant => Ok(format!("{a}.determinant()")),
            // Of a matrix with no inverse WGSL promises nothing; zero,
            // rather than glam's assertion.
            M::Inverse => Ok(format!("{a}.inverse_or_zero()")),
            M::CountOneBits => count("count_ones"),
            M::CountLeadingZeros => count("leading_zeros"),
            M::CountTrailingZeros => count("trailing_zeros"),
            M::ReverseBits => method("reverse_bits"),
            M::FirstLeadingBit => one(&|x| format!("wgsl_rt::first_leading_bit_{int}({x})")),
            M::FirstTrailingBit if signed => {
                one(&|x| format!("(wgsl_rt::first_trailing_bit({x} as u32) as i32)"))
            }
            M::FirstTrailingBit => one(&|x| format!("wgsl_rt::first_trailing_bit({x})")),
            M::ExtractBits => {
                three(&|x, o, n| format!("wgsl_rt::extract_bits_{int}({x}, {o}, {n})"))
            }
            M::InsertBits => {
                let ((b, shape_b), (c, _), (d, _)) = (need(b)?, need(c)?, need(d)?);
                cw(result, [(a, shape_a), (b.as_str(), shape_b)], |[x, y]| {
                    format!("wgsl_rt::insert_bits_{int}({x}, {y}, {c}, {d})")
                })
            }
            M::Modf | M::Frexp => {
                // Both come back as a struct naga declares: the fraction,
                // then the whole part or the exponent.
                let ty = self.info[expr]
                    .ty
                    .handle()
                    .ok_or("a builtin's result with no type")?;
                let s = self.m.strukt(ty)?;
                let (Some(first), Some(second)) = (s.fields.first(), s.fields.get(1)) else {
                    return Err(format!("{fun:?} with a result of fewer than two members"));
                };
                let exponent = match shape_a {
                    Shape::Vector(size, _) => Shape::Vector(size, ScalarKind::Sint),
                    other => other,
                };
                let (fraction, rest) = if fun == M::Modf {
                    (
                        cw(shape_a, [(a, shape_a)], |[x]| {
                            format!("({x} - {x}.trunc())")
                        })?,
                        cw(shape_a, [(a, shape_a)], |[x]| format!("{x}.trunc()"))?,
                    )
                } else {
                    (
                        cw(shape_a, [(a, shape_a)], |[x]| {
                            format!("wgsl_rt::frexp({x}).0")
                        })?,
                        cw(exponent, [(a, shape_a)], |[x]| {
                            format!("wgsl_rt::frexp({x}).1")
                        })?,
                    )
                };
                Ok(format!(
                    "{} {{ {first}: {fraction}, {second}: {rest} }}",
                    s.name
                ))
            }
            other => Err(format!("the builtin {other:?}")),
        }
    }

    fn statements(&mut self, block: &Block) -> Result<(), String> {
        block
            .iter()
            .try_for_each(|statement| self.statement(statement))
    }

    /// A block in braces of its own: its `let`s end with it.
    fn scoped(&mut self, block: &Block) -> Result<(), String> {
        let mark = self.scope.len();
        self.depth += 1;
        let done = self.statements(block);
        self.depth -= 1;
        self.leave(mark);
        done
    }

    fn leave(&mut self, mark: usize) {
        for expr in self.scope.drain(mark..) {
            self.baked.remove(&expr);
        }
    }

    fn statement(&mut self, statement: &Statement) -> Result<(), String> {
        match *statement {
            Statement::Emit(ref range) => {
                for expr in range.clone() {
                    // A pointer is written where it is used.
                    if self.shape(expr).1 {
                        continue;
                    }
                    let value = self.render(expr)?;
                    self.line(&format!("let _e{} = {value};", expr.index()));
                    self.hold(expr);
                }
            }
            Statement::Block(ref block) => {
                self.line("{");
                self.scoped(block)?;
                self.line("}");
            }
            Statement::If {
                condition,
                ref accept,
                ref reject,
            } => {
                let condition = self.expr(condition)?;
                self.line(&format!("if {condition} {{"));
                self.scoped(accept)?;
                if !reject.is_empty() {
                    self.line("} else {");
                    self.scoped(reject)?;
                }
                self.line("}");
            }
            Statement::Switch {
                selector,
                ref cases,
            } => {
                let selector = self.expr(selector)?;
                self.labels += 1;
                let label = self.labels;
                // A `match` in a labelled block, which a `break` leaves.
                self.line(&format!("'s{label}: {{"));
                self.depth += 1;
                self.line(&format!("match {selector} {{"));
                self.depth += 1;
                self.targets.push(Target::Switch { label });
                // Cases that share a body come as empty ones falling
                // through to it. The default goes last: in Rust it would
                // hide every case after it.
                let mut patterns: Vec<String> = Vec::new();
                let mut default = None;
                for case in cases {
                    patterns.push(match case.value {
                        SwitchValue::I32(v) => format!("{v}i32"),
                        SwitchValue::U32(v) => format!("{v}u32"),
                        SwitchValue::Default => "_".to_owned(),
                    });
                    if case.fall_through {
                        if !case.body.is_empty() {
                            return Err("a switch case that falls through after statements".into());
                        }
                        continue;
                    }
                    if patterns.iter().any(|p| p == "_") {
                        default = Some(&case.body);
                    } else {
                        self.line(&format!("{} => {{", patterns.join(" | ")));
                        self.scoped(&case.body)?;
                        self.line("}");
                    }
                    patterns.clear();
                }
                self.line("_ => {");
                if let Some(body) = default {
                    self.scoped(body)?;
                }
                self.line("}");
                self.targets.pop();
                self.depth -= 1;
                self.line("}");
                self.depth -= 1;
                self.line("}");
            }
            Statement::Loop {
                ref body,
                ref continuing,
                break_if,
            } => {
                self.labels += 1;
                let label = self.labels;
                // Only a loop with `continue` needs its body set apart, so
                // that leaving it lands on the `continuing` part.
                let apart = continues(body) && (!continuing.is_empty() || break_if.is_some());
                self.line(&format!("'l{label}: loop {{"));
                let mark = self.scope.len();
                self.depth += 1;
                self.targets.push(Target::Loop { label, body: apart });
                if apart {
                    self.line(&format!("'b{label}: {{"));
                    self.scoped(body)?;
                    self.line("}");
                } else {
                    self.statements(body)?;
                }
                self.targets.pop();
                self.statements(continuing)?;
                if let Some(condition) = break_if {
                    let condition = self.expr(condition)?;
                    self.line(&format!("if {condition} {{ break 'l{label}; }}"));
                }
                self.depth -= 1;
                self.leave(mark);
                self.line("}");
            }
            Statement::Break => match self.targets.last() {
                Some(Target::Loop { label, .. }) => self.line(&format!("break 'l{label};")),
                Some(Target::Switch { label }) => self.line(&format!("break 's{label};")),
                None => return Err("a break outside a loop or switch".into()),
            },
            Statement::Continue => {
                let target = self.targets.iter().rev().find_map(|target| match *target {
                    Target::Loop { label, body } => Some((label, body)),
                    Target::Switch { .. } => None,
                });
                match target {
                    Some((label, true)) => self.line(&format!("break 'b{label};")),
                    Some((label, false)) => self.line(&format!("continue 'l{label};")),
                    None => return Err("a continue outside a loop".into()),
                }
            }
            Statement::Return { value: Some(value) } => {
                let value = self.expr(value)?;
                self.line(&format!("return {value};"));
            }
            Statement::Return { value: None } => self.line("return;"),
            Statement::Store { pointer, value } => {
                let (place, value) = (self.place(pointer, true)?, self.expr(value)?);
                self.line(&format!("{place} = {value};"));
            }
            Statement::Call {
                function,
                ref arguments,
                result,
            } => {
                let m = self.m;
                let mut call = format!("{}(g", m.function(function)?);
                let parameters = &m.module.functions[function].arguments;
                for (&argument, parameter) in arguments.iter().zip(parameters) {
                    let by_pointer = matches!(
                        m.module.types[parameter.ty].inner,
                        TypeInner::Pointer { .. }
                    );
                    let text = if by_pointer {
                        format!("&mut {}", self.place(argument, true)?)
                    } else {
                        self.expr(argument)?
                    };
                    let _ = write!(call, ", {text}");
                }
                call.push_str(");");
                match result {
                    Some(result) => {
                        self.line(&format!("let _e{} = {call}", result.index()));
                        self.hold(result);
                    }
                    None => self.line(&call),
                }
            }
            Statement::Kill => return Err("discard".into()),
            ref other => {
                let text = format!("{other:?}");
                let end = text
                    .find(|c: char| !c.is_alphanumeric())
                    .unwrap_or(text.len());
                return Err(format!("the statement {}", text.get(..end).unwrap_or("?")));
            }
        }
        Ok(())
    }

    /// `expr` is now held in a `let` of the innermost block.
    fn hold(&mut self, expr: Handle<Expression>) {
        self.baked.insert(expr);
        self.emitted.insert(expr);
        self.scope.push(expr);
    }
}

/// `fun` as a Rust function called `name`.
pub(crate) fn write(
    m: &Gen,
    handle: Handle<Function>,
    fun: &Function,
    name: &str,
) -> Result<String, String> {
    let mut f = FnGen {
        m,
        fun,
        info: &m.info[handle],
        name,
        args: Vec::new(),
        locals: HashMap::new(),
        baked: HashSet::new(),
        emitted: HashSet::new(),
        scope: Vec::new(),
        targets: Vec::new(),
        labels: 0,
        depth: 1,
        out: String::new(),
    };
    let mut used = HashSet::new();
    let mut signature = format!("pub fn {name}(g: &Globals<'_>");
    for (i, argument) in fun.arguments.iter().enumerate() {
        let base = argument.name.clone().unwrap_or_else(|| format!("arg{i}"));
        let argument_name = f.fresh(&base, &mut used);
        let ty = match m.module.types[argument.ty].inner {
            TypeInner::Pointer {
                base,
                space: AddressSpace::Function,
            } => format!("&mut {}", m.ty(base)?),
            TypeInner::Pointer { .. } | TypeInner::ValuePointer { .. } => {
                return Err(format!(
                    "the parameter {base} is a pointer to something other than a local"
                ));
            }
            _ => m.ty(argument.ty)?,
        };
        let _ = write!(signature, ", {argument_name}: {ty}");
        f.args.push(argument_name);
    }
    signature.push(')');
    if let Some(result) = &fun.result {
        let _ = write!(signature, " -> {}", m.ty(result.ty)?);
    }
    // WGSL's locals live for the whole function, each under a name of its
    // own, so they are all declared first.
    for (local, variable) in fun.local_variables.iter() {
        let local_name = f.fresh(variable.name.as_deref().unwrap_or("local"), &mut used);
        let init = match variable.init {
            Some(init) => f.expr(init)?,
            None => m.zero(variable.ty)?,
        };
        f.line(&format!(
            "let mut {local_name}: {} = {init};",
            m.ty(variable.ty)?
        ));
        f.locals.insert(local, local_name);
    }
    f.statements(&fun.body)?;
    // Where Rust cannot see that every path returned, it is given a value
    // that is never reached.
    if let Some(result) = &fun.result
        && !matches!(fun.body.last(), Some(Statement::Return { .. }))
    {
        let zero = m.zero(result.ty)?;
        f.line(&zero);
    }
    let inline = if fun.expressions.len() <= 48 {
        "#[inline]\n"
    } else {
        ""
    };
    Ok(format!(
        "{}{inline}{signature} {{\n{}}}\n\n",
        m.allow(),
        f.out
    ))
}
