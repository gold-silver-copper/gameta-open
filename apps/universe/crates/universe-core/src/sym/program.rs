//! A tree as a short program of steps on a stack, so a shader can evaluate the very
//! expression the CPU does: the program is data (pairs of numbers, an op and its argument)
//! that the scene's WGSL reads and runs, and [`run`] runs it the same way here.

use super::tree::{S, Tree};

/// The ops, by their number in the program.
pub mod op {
    /// Push the argument.
    pub const NUMBER: f32 = 0.;
    /// Push the point's x, y or z.
    pub const X: f32 = 1.;
    pub const Y: f32 = 2.;
    pub const Z: f32 = 3.;
    /// Pop two, push their sum or product.
    pub const ADD: f32 = 4.;
    pub const MUL: f32 = 5.;
    /// Pop one, push it to the whole power the argument is.
    pub const POWI: f32 = 6.;
    /// Pop one, push it to the power the argument is (it must not be negative).
    pub const POWF: f32 = 7.;
    pub const SQRT: f32 = 8.;
    pub const EXP: f32 = 9.;
    pub const SIN: f32 = 10.;
    pub const COS: f32 = 11.;
    pub const LN: f32 = 12.;
}

/// The most a program's stack holds.
pub const STACK: usize = 16;

/// `t` as a program in the point (x, y, z) given by the symbols `xyz` (by place in its book);
/// every other symbol is read as its value in `values`. None where it has a derivative or an
/// antiderivative undone, a power that is not a number, or needs a deeper stack.
pub fn compile(t: &Tree, xyz: [u16; 3], values: &[f64]) -> Option<Vec<f32>> {
    let mut out = Vec::new();
    let depth = emit(t, xyz, values, &mut out)?;
    (depth <= STACK).then_some(out)
}

/// Push `t`'s steps; how deep the stack goes.
fn emit(t: &Tree, xyz: [u16; 3], values: &[f64], out: &mut Vec<f32>) -> Option<usize> {
    let kid = |i: usize| t.kids.get(i);
    let mut push = |o: f32, a: f32| {
        out.push(o);
        out.push(a);
    };
    match t.op {
        S::Num(r) => {
            push(op::NUMBER, r.f64() as f32);
            Some(1)
        }
        S::Real(b) => {
            push(op::NUMBER, f64::from_bits(b) as f32);
            Some(1)
        }
        S::Var(v) => {
            match xyz.iter().position(|&a| a == v) {
                Some(0) => push(op::X, 0.),
                Some(1) => push(op::Y, 0.),
                Some(_) => push(op::Z, 0.),
                None => push(op::NUMBER, values.get(usize::from(v)).copied()? as f32),
            }
            Some(1)
        }
        S::Add | S::Mul => {
            let a = emit(kid(0)?, xyz, values, out)?;
            let b = emit(kid(1)?, xyz, values, out)?;
            out.push(if t.op == S::Add { op::ADD } else { op::MUL });
            out.push(0.);
            Some(a.max(b + 1))
        }
        S::Pow => {
            let a = emit(kid(0)?, xyz, values, out)?;
            let e = kid(1)?.num()?;
            if e.is_int() {
                out.extend([op::POWI, e.n as f32]);
            } else if e.n == 1 && e.d == 2 {
                out.extend([op::SQRT, 0.]);
            } else {
                out.extend([op::POWF, e.f64() as f32]);
            }
            Some(a)
        }
        S::Exp | S::Sin | S::Cos | S::Ln => {
            let a = emit(kid(0)?, xyz, values, out)?;
            let o = match t.op {
                S::Exp => op::EXP,
                S::Sin => op::SIN,
                S::Cos => op::COS,
                _ => op::LN,
            };
            out.extend([o, 0.]);
            Some(a)
        }
        // The shader has no size of its own: |a| = √(a²).
        S::Abs => {
            let a = emit(kid(0)?, xyz, values, out)?;
            out.extend([op::POWI, 2., op::SQRT, 0.]);
            Some(a)
        }
        S::D | S::Int => None,
    }
}

/// A whole power, as the shader takes it: repeated products, a negative one inverted.
pub fn powi(a: f64, n: i32) -> f64 {
    let mut out = 1.;
    for _ in 0..n.unsigned_abs().min(32) {
        out *= a;
    }
    if n < 0 { 1. / out } else { out }
}

/// The program run at point `p`, as the shader runs it (in f64 here).
pub fn run(program: &[f32], p: [f64; 3]) -> f64 {
    let mut st = [0f64; STACK];
    let mut sp = 0usize;
    for [o, a] in program.as_chunks::<2>().0 {
        let (o, a) = (*o, f64::from(*a));
        let top = sp
            .checked_sub(1)
            .and_then(|i| st.get(i).copied())
            .unwrap_or(0.);
        let one = |v: f64, st: &mut [f64; STACK], sp: usize| {
            if let Some(s) = sp.checked_sub(1).and_then(|i| st.get_mut(i)) {
                *s = v;
            }
        };
        if o == op::NUMBER || o == op::X || o == op::Y || o == op::Z {
            let v = if o == op::NUMBER {
                a
            } else if o == op::X {
                p[0]
            } else if o == op::Y {
                p[1]
            } else {
                p[2]
            };
            if let Some(s) = st.get_mut(sp) {
                *s = v;
            }
            sp = (sp + 1).min(STACK);
        } else if o == op::ADD || o == op::MUL {
            sp = sp.saturating_sub(1);
            let b = st.get(sp).copied().unwrap_or(0.);
            let a0 = sp
                .checked_sub(1)
                .and_then(|i| st.get(i).copied())
                .unwrap_or(0.);
            one(if o == op::ADD { a0 + b } else { a0 * b }, &mut st, sp);
        } else if o == op::POWI {
            one(powi(top, a as i32), &mut st, sp);
        } else if o == op::POWF {
            one(top.max(0.).powf(a), &mut st, sp);
        } else if o == op::SQRT {
            one(top.max(0.).sqrt(), &mut st, sp);
        } else if o == op::EXP {
            one(top.exp(), &mut st, sp);
        } else if o == op::SIN {
            one(top.sin(), &mut st, sp);
        } else if o == op::COS {
            one(top.cos(), &mut st, sp);
        } else if o == op::LN {
            one(top.ln(), &mut st, sp);
        }
    }
    st.first().copied().unwrap_or(0.)
}

/// The shader's side: a WGSL function `name(p) -> f32` that runs the program stored at
/// `D(at + 1)` on, its length in steps at `D(at)`.
pub fn wgsl(name: &str, at: usize) -> String {
    format!(
        "fn {name}(p: vec3<f32>) -> f32 {{\n\
         \x20   var st: array<f32, {STACK}>;\n\
         \x20   var sp = 0;\n\
         \x20   let n = i32(D({at}));\n\
         \x20   for (var i = 0; i < n; i = i + 1) {{\n\
         \x20       let o = i32(D({at} + 1 + 2 * i));\n\
         \x20       let a = D({at} + 2 + 2 * i);\n\
         \x20       let top = st[max(sp - 1, 0)];\n\
         \x20       if (o <= 3) {{\n\
         \x20           var v = a;\n\
         \x20           if (o == 1) {{ v = p.x; }} else if (o == 2) {{ v = p.y; }} else if (o == 3) {{ v = p.z; }}\n\
         \x20           st[min(sp, {last})] = v;\n\
         \x20           sp = min(sp + 1, {STACK});\n\
         \x20       }} else if (o == 4 || o == 5) {{\n\
         \x20           sp = max(sp - 1, 0);\n\
         \x20           let b = st[sp];\n\
         \x20           let k = max(sp - 1, 0);\n\
         \x20           st[k] = select(st[k] * b, st[k] + b, o == 4);\n\
         \x20       }} else {{\n\
         \x20           var v = top;\n\
         \x20           if (o == 6) {{\n\
         \x20               var acc = 1.0;\n\
         \x20               let m = min(abs(i32(a)), 32);\n\
         \x20               for (var j = 0; j < m; j = j + 1) {{ acc = acc * top; }}\n\
         \x20               v = select(acc, 1.0 / acc, a < 0.0);\n\
         \x20           }} else if (o == 7) {{ v = pow(max(top, 0.0), a); }}\n\
         \x20           else if (o == 8) {{ v = sqrt(max(top, 0.0)); }}\n\
         \x20           else if (o == 9) {{ v = exp(top); }}\n\
         \x20           else if (o == 10) {{ v = sin(top); }}\n\
         \x20           else if (o == 11) {{ v = cos(top); }}\n\
         \x20           else if (o == 12) {{ v = log(top); }}\n\
         \x20           st[max(sp - 1, 0)] = v;\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   return st[0];\n\
         }}\n",
        last = STACK - 1
    )
}
