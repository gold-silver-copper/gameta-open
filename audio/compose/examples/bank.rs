//! Bench only (never merged): ways to write a bank of modes.
#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct D4 { b: [f64; 4], br: [f64; 4], a1: [f64; 4], a2: [f64; 4], rock: [f64; 4], air0: [f64; 4], air1: [f64; 4], s1: [f64; 4], s2: [f64; 4], }
#[inline(never)]
fn run_d4(gs: &mut [D4], fs: f64, ft: f64) -> [f64; 4] {
let (mut u0, mut u1, mut u2, mut u3) = (0.0, 0.0, 0.0, 0.0);
let (mut v0, mut v1, mut v2, mut v3) = (0.0, 0.0, 0.0, 0.0);
let (mut w0, mut w1, mut w2, mut w3) = (0.0, 0.0, 0.0, 0.0);
let (mut x0, mut x1, mut x2, mut x3) = (0.0, 0.0, 0.0, 0.0);
for g in gs {
let [b_0, b_1, b_2, b_3] = g.b;
let [br_0, br_1, br_2, br_3] = g.br;
let [a1_0, a1_1, a1_2, a1_3] = g.a1;
let [a2_0, a2_1, a2_2, a2_3] = g.a2;
let [rock_0, rock_1, rock_2, rock_3] = g.rock;
let [air0_0, air0_1, air0_2, air0_3] = g.air0;
let [air1_0, air1_1, air1_2, air1_3] = g.air1;
let [s1_0, s1_1, s1_2, s1_3] = g.s1;
let [s2_0, s2_1, s2_2, s2_3] = g.s2;
let bx0 = b_0 * fs + br_0 * ft;
let bx1 = b_1 * fs + br_1 * ft;
let bx2 = b_2 * fs + br_2 * ft;
let bx3 = b_3 * fs + br_3 * ft;
let y0 = bx0 + s1_0;
let y1 = bx1 + s1_1;
let y2 = bx2 + s1_2;
let y3 = bx3 + s1_3;
let n0 = s2_0 - a1_0 * y0;
let n1 = s2_1 - a1_1 * y1;
let n2 = s2_2 - a1_2 * y2;
let n3 = s2_3 - a1_3 * y3;
g.s1 = [n0, n1, n2, n3];
g.s2 = [-bx0 - a2_0 * y0, -bx1 - a2_1 * y1, -bx2 - a2_2 * y2, -bx3 - a2_3 * y3];
u0 += air0_0 * y0;
u1 += air0_1 * y1;
u2 += air0_2 * y2;
u3 += air0_3 * y3;
v0 += air1_0 * y0;
v1 += air1_1 * y1;
v2 += air1_2 * y2;
v3 += air1_3 * y3;
w0 += n0;
w1 += n1;
w2 += n2;
w3 += n3;
x0 += rock_0 * n0;
x1 += rock_1 * n1;
x2 += rock_2 * n2;
x3 += rock_3 * n3;
}
[u0 + u1 + u2 + u3, v0 + v1 + v2 + v3, w0 + w1 + w2 + w3, x0 + x1 + x2 + x3]
}
#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct F4 { b: [f32; 4], br: [f32; 4], a1: [f32; 4], a2: [f32; 4], rock: [f32; 4], air0: [f32; 4], air1: [f32; 4], s1: [f32; 4], s2: [f32; 4], }
#[inline(never)]
fn run_f4(gs: &mut [F4], fs: f32, ft: f32) -> [f32; 4] {
let (mut u0, mut u1, mut u2, mut u3) = (0.0, 0.0, 0.0, 0.0);
let (mut v0, mut v1, mut v2, mut v3) = (0.0, 0.0, 0.0, 0.0);
let (mut w0, mut w1, mut w2, mut w3) = (0.0, 0.0, 0.0, 0.0);
let (mut x0, mut x1, mut x2, mut x3) = (0.0, 0.0, 0.0, 0.0);
for g in gs {
let [b_0, b_1, b_2, b_3] = g.b;
let [br_0, br_1, br_2, br_3] = g.br;
let [a1_0, a1_1, a1_2, a1_3] = g.a1;
let [a2_0, a2_1, a2_2, a2_3] = g.a2;
let [rock_0, rock_1, rock_2, rock_3] = g.rock;
let [air0_0, air0_1, air0_2, air0_3] = g.air0;
let [air1_0, air1_1, air1_2, air1_3] = g.air1;
let [s1_0, s1_1, s1_2, s1_3] = g.s1;
let [s2_0, s2_1, s2_2, s2_3] = g.s2;
let bx0 = b_0 * fs + br_0 * ft;
let bx1 = b_1 * fs + br_1 * ft;
let bx2 = b_2 * fs + br_2 * ft;
let bx3 = b_3 * fs + br_3 * ft;
let y0 = bx0 + s1_0;
let y1 = bx1 + s1_1;
let y2 = bx2 + s1_2;
let y3 = bx3 + s1_3;
let n0 = s2_0 - a1_0 * y0;
let n1 = s2_1 - a1_1 * y1;
let n2 = s2_2 - a1_2 * y2;
let n3 = s2_3 - a1_3 * y3;
g.s1 = [n0, n1, n2, n3];
g.s2 = [-bx0 - a2_0 * y0, -bx1 - a2_1 * y1, -bx2 - a2_2 * y2, -bx3 - a2_3 * y3];
u0 += air0_0 * y0;
u1 += air0_1 * y1;
u2 += air0_2 * y2;
u3 += air0_3 * y3;
v0 += air1_0 * y0;
v1 += air1_1 * y1;
v2 += air1_2 * y2;
v3 += air1_3 * y3;
w0 += n0;
w1 += n1;
w2 += n2;
w3 += n3;
x0 += rock_0 * n0;
x1 += rock_1 * n1;
x2 += rock_2 * n2;
x3 += rock_3 * n3;
}
[u0 + u1 + u2 + u3, v0 + v1 + v2 + v3, w0 + w1 + w2 + w3, x0 + x1 + x2 + x3]
}
#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct F8 { b: [f32; 8], br: [f32; 8], a1: [f32; 8], a2: [f32; 8], rock: [f32; 8], air0: [f32; 8], air1: [f32; 8], s1: [f32; 8], s2: [f32; 8], }
fn run_f8(gs: &mut [F8], fs: f32, ft: f32) -> [f32; 4] {
let (mut u0, mut u1, mut u2, mut u3, mut u4, mut u5, mut u6, mut u7) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
let (mut v0, mut v1, mut v2, mut v3, mut v4, mut v5, mut v6, mut v7) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
let (mut w0, mut w1, mut w2, mut w3, mut w4, mut w5, mut w6, mut w7) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
let (mut x0, mut x1, mut x2, mut x3, mut x4, mut x5, mut x6, mut x7) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
for g in gs {
let [b_0, b_1, b_2, b_3, b_4, b_5, b_6, b_7] = g.b;
let [br_0, br_1, br_2, br_3, br_4, br_5, br_6, br_7] = g.br;
let [a1_0, a1_1, a1_2, a1_3, a1_4, a1_5, a1_6, a1_7] = g.a1;
let [a2_0, a2_1, a2_2, a2_3, a2_4, a2_5, a2_6, a2_7] = g.a2;
let [rock_0, rock_1, rock_2, rock_3, rock_4, rock_5, rock_6, rock_7] = g.rock;
let [air0_0, air0_1, air0_2, air0_3, air0_4, air0_5, air0_6, air0_7] = g.air0;
let [air1_0, air1_1, air1_2, air1_3, air1_4, air1_5, air1_6, air1_7] = g.air1;
let [s1_0, s1_1, s1_2, s1_3, s1_4, s1_5, s1_6, s1_7] = g.s1;
let [s2_0, s2_1, s2_2, s2_3, s2_4, s2_5, s2_6, s2_7] = g.s2;
let bx0 = b_0 * fs + br_0 * ft;
let bx1 = b_1 * fs + br_1 * ft;
let bx2 = b_2 * fs + br_2 * ft;
let bx3 = b_3 * fs + br_3 * ft;
let bx4 = b_4 * fs + br_4 * ft;
let bx5 = b_5 * fs + br_5 * ft;
let bx6 = b_6 * fs + br_6 * ft;
let bx7 = b_7 * fs + br_7 * ft;
let y0 = bx0 + s1_0;
let y1 = bx1 + s1_1;
let y2 = bx2 + s1_2;
let y3 = bx3 + s1_3;
let y4 = bx4 + s1_4;
let y5 = bx5 + s1_5;
let y6 = bx6 + s1_6;
let y7 = bx7 + s1_7;
let n0 = s2_0 - a1_0 * y0;
let n1 = s2_1 - a1_1 * y1;
let n2 = s2_2 - a1_2 * y2;
let n3 = s2_3 - a1_3 * y3;
let n4 = s2_4 - a1_4 * y4;
let n5 = s2_5 - a1_5 * y5;
let n6 = s2_6 - a1_6 * y6;
let n7 = s2_7 - a1_7 * y7;
g.s1 = [n0, n1, n2, n3, n4, n5, n6, n7];
g.s2 = [-bx0 - a2_0 * y0, -bx1 - a2_1 * y1, -bx2 - a2_2 * y2, -bx3 - a2_3 * y3, -bx4 - a2_4 * y4, -bx5 - a2_5 * y5, -bx6 - a2_6 * y6, -bx7 - a2_7 * y7];
u0 += air0_0 * y0;
u1 += air0_1 * y1;
u2 += air0_2 * y2;
u3 += air0_3 * y3;
u4 += air0_4 * y4;
u5 += air0_5 * y5;
u6 += air0_6 * y6;
u7 += air0_7 * y7;
v0 += air1_0 * y0;
v1 += air1_1 * y1;
v2 += air1_2 * y2;
v3 += air1_3 * y3;
v4 += air1_4 * y4;
v5 += air1_5 * y5;
v6 += air1_6 * y6;
v7 += air1_7 * y7;
w0 += n0;
w1 += n1;
w2 += n2;
w3 += n3;
w4 += n4;
w5 += n5;
w6 += n6;
w7 += n7;
x0 += rock_0 * n0;
x1 += rock_1 * n1;
x2 += rock_2 * n2;
x3 += rock_3 * n3;
x4 += rock_4 * n4;
x5 += rock_5 * n5;
x6 += rock_6 * n6;
x7 += rock_7 * n7;
}
[u0 + u1 + u2 + u3 + u4 + u5 + u6 + u7, v0 + v1 + v2 + v3 + v4 + v5 + v6 + v7, w0 + w1 + w2 + w3 + w4 + w5 + w6 + w7, x0 + x1 + x2 + x3 + x4 + x5 + x6 + x7]
}

// Structure of arrays, in chunks of 8, plain index loops.
#[inline(never)]
fn run_loop(gs: &mut [F8], fs: f32, ft: f32) -> [f32; 4] {
    let mut acc = [[0.0f32; 8]; 4];
    for g in gs {
        let mut y = [0.0f32; 8];
        let mut bx = [0.0f32; 8];
        for l in 0..8 { bx[l] = g.b[l] * fs + g.br[l] * ft; }
        for l in 0..8 { y[l] = bx[l] + g.s1[l]; }
        for l in 0..8 { g.s1[l] = g.s2[l] - g.a1[l] * y[l]; }
        for l in 0..8 { g.s2[l] = -bx[l] - g.a2[l] * y[l]; }
        for l in 0..8 { acc[0][l] += g.air0[l] * y[l]; }
        for l in 0..8 { acc[1][l] += g.air1[l] * y[l]; }
        for l in 0..8 { acc[2][l] += g.s1[l]; }
        for l in 0..8 { acc[3][l] += g.rock[l] * g.s1[l]; }
    }
    acc.map(|a| a.iter().sum())
}
#[inline(always)]
fn each(mut a: [f32; 8], b: [f32; 8], f: impl Fn(f32, f32) -> f32) -> [f32; 8] {
    for (x, y) in a.iter_mut().zip(&b) { *x = f(*x, *y); }
    a
}
#[inline(never)]
fn run_each(gs: &mut [F8], fs: f32, ft: f32) -> [f32; 4] {
    let mut to = [[0.0f32; 8]; 4];
    for g in gs {
        let bx = each(g.b, g.br, |b, br| b * fs + br * ft);
        let y = each(bx, g.s1, |x, p| x + p);
        g.s1 = each(g.s2, each(g.a1, y, |a, y| a * y), |p, x| p - x);
        g.s2 = each(bx, each(g.a2, y, |a, y| a * y), |x, z| -x - z);
        let [e0, e1, h, r] = &mut to;
        *e0 = each(*e0, each(g.air0, y, |e, y| e * y), |a, x| a + x);
        *e1 = each(*e1, each(g.air1, y, |e, y| e * y), |a, x| a + x);
        *h = each(*h, g.s1, |a, x| a + x);
        *r = each(*r, each(g.rock, g.s1, |r, n| r * n), |a, x| a + x);
    }
    to.map(|a| a.iter().sum())
}

#[inline(never)]
fn total(v: &[f32; 8]) -> f32 {
    v.iter().sum()
}
#[inline(never)]
fn run_apart(gs: &mut [F8], fs: f32, ft: f32) -> [f32; 4] {
    let mut to = [[0.0f32; 8]; 4];
    for g in gs {
        let bx = each(g.b, g.br, |b, br| b * fs + br * ft);
        let y = each(bx, g.s1, |x, p| x + p);
        g.s1 = each(g.s2, each(g.a1, y, |a, y| a * y), |p, x| p - x);
        g.s2 = each(bx, each(g.a2, y, |a, y| a * y), |x, z| -x - z);
        let [e0, e1, h, r] = &mut to;
        *e0 = each(*e0, each(g.air0, y, |e, y| e * y), |a, x| a + x);
        *e1 = each(*e1, each(g.air1, y, |e, y| e * y), |a, x| a + x);
        *h = each(*h, g.s1, |a, x| a + x);
        *r = each(*r, each(g.rock, g.s1, |r, n| r * n), |a, x| a + x);
    }
    let [a, b, c, d] = to;
    [total(&a), total(&b), total(&c), total(&d)]
}

fn make_d4(m: usize) -> Vec<D4> {
    (0..m / 4).map(|k| {
        let at = |f: fn(f64, f64) -> f64| std::array::from_fn(|l| { let i = (k * 4 + l) as f64; f(i, 0.0055 * (1.0 + i * 0.03)) as f64 });
        D4 { b: at(|_, w| 0.01 * w), br: at(|i, w| 0.004 * w * (i * 1.3).sin()), a1: at(|_, w| -2.0 * w.cos() / (1.0 + w / 60.0)), a2: at(|_, w| (1.0 - w / 60.0) / (1.0 + w / 60.0)), rock: at(|i, _| 0.4 * (i * 1.3).sin()), air0: at(|i, _| (i * 0.7).cos()), air1: at(|i, _| (i * 0.9).cos()), s1: [0.0; 4], s2: [0.0; 4] }
    }).collect()
}

fn make_f4(m: usize) -> Vec<F4> {
    (0..m / 4).map(|k| {
        let at = |f: fn(f64, f64) -> f64| std::array::from_fn(|l| { let i = (k * 4 + l) as f64; f(i, 0.0055 * (1.0 + i * 0.03)) as f32 });
        F4 { b: at(|_, w| 0.01 * w), br: at(|i, w| 0.004 * w * (i * 1.3).sin()), a1: at(|_, w| -2.0 * w.cos() / (1.0 + w / 60.0)), a2: at(|_, w| (1.0 - w / 60.0) / (1.0 + w / 60.0)), rock: at(|i, _| 0.4 * (i * 1.3).sin()), air0: at(|i, _| (i * 0.7).cos()), air1: at(|i, _| (i * 0.9).cos()), s1: [0.0; 4], s2: [0.0; 4] }
    }).collect()
}

fn make_f8(m: usize) -> Vec<F8> {
    (0..m / 8).map(|k| {
        let at = |f: fn(f64, f64) -> f64| std::array::from_fn(|l| { let i = (k * 8 + l) as f64; f(i, 0.0055 * (1.0 + i * 0.03)) as f32 });
        F8 { b: at(|_, w| 0.01 * w), br: at(|i, w| 0.004 * w * (i * 1.3).sin()), a1: at(|_, w| -2.0 * w.cos() / (1.0 + w / 60.0)), a2: at(|_, w| (1.0 - w / 60.0) / (1.0 + w / 60.0)), rock: at(|i, _| 0.4 * (i * 1.3).sin()), air0: at(|i, _| (i * 0.7).cos()), air1: at(|i, _| (i * 0.9).cos()), s1: [0.0; 8], s2: [0.0; 8] }
    }).collect()
}

macro_rules! time {
    ($name:literal, $make:expr, $run:ident, $t:ty) => {{
        let mut best = f64::MAX;
        let mut end = 0.0;
        for _ in 0..9 {
            let mut gs = $make;
            let mut held = 0.0 as $t;
            let from = std::time::Instant::now();
            for k in 0..51_200 {
                let x = if k % 400 == 0 { 1.0 } else { 0.0 } as $t;
                let o = std::hint::black_box($run(&mut gs, x - 1e-3 * held, 0.3 * x));
                held = o[2];
                end = f64::from(o[0]);
            }
            best = best.min(from.elapsed().as_secs_f64() * 1e6 / 100.0);
        }
        println!("BANK {} {best:.1} us a block of 256 (two a frame), last {end:.6e}", $name);
    }};
}
fn main() {
    time!("f64 x4 by hand (now)", make_d4(320), run_d4, f64);
    time!("f32 x4 by hand", make_f4(320), run_f4, f32);
    time!("f32 x8 index loops", make_f8(320), run_loop, f32);
    time!("f32 x8 each (3f731132)", make_f8(320), run_each, f32);
    time!("f32 x8 each, summed apart", make_f8(320), run_apart, f32);
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    println!("CPU {}", cpu.lines().find(|l| l.starts_with("model name")).unwrap_or("?"));
    std::fs::write("bank.rs", include_str!("bank.rs")).unwrap();
    let out = std::process::Command::new("rustc")
        .args(["-C", "opt-level=3", "-C", "codegen-units=1", "--edition", "2024", "--emit", "asm", "-o", "bank.s", "bank.rs"])
        .output()
        .unwrap();
    println!("RUSTC {} {}", out.status, String::from_utf8_lossy(&out.stderr).lines().take(6).collect::<Vec<_>>().join(" / "));
    let text = std::fs::read_to_string("bank.s").unwrap_or_default();
    let mut on = false;
    for l in text.lines() {
        if l.ends_with(':') && l.contains("run_") {
            on = true;
        } else if l.contains(".cfi_endproc") {
            on = false;
        }
        if on {
            println!("ASM {l}");
        }
    }
}
