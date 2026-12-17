//! A form's WGSL run on the GPU at many points, its value and gradient read back against the
//! CPU's evaluation of the same form.

use universe::algebra::{At, Form};
use wgpu::util::DeviceExt;

/// The value and gradient of `form`'s root at each point, from the GPU.
fn on_gpu(
    gpu: &gpu::Gpu,
    form: &Form,
    at: &At,
    points: &[[f64; 3]],
) -> Result<Vec<[f32; 4]>, String> {
    let slots = form.slots(0, at.params.len());
    let mut data = Vec::new();
    form.pack(&slots, at, &mut data);
    data.resize(slots.end.max(1), 0.);
    let src = format!(
        "@group(0) @binding(0) var<storage, read> data: array<f32>;\n\
         @group(0) @binding(1) var<storage, read> pts: array<vec4<f32>>;\n\
         @group(0) @binding(2) var<storage, read_write> out: array<vec4<f32>>;\n\
         fn D(i: i32) -> f32 {{ return data[clamp(i, 0, i32(arrayLength(&data)) - 1)]; }}\n\
         {}\n\
         @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3<u32>) {{\n\
             let i = id.x;\n\
             if (i >= arrayLength(&out)) {{ return; }}\n\
             out[i] = phi(pts[i].xyz);\n\
         }}\n",
        form.wgsl("phi", form.root, &slots)
    );
    dispatch(gpu, src, &data, points)
}

/// `src` (which defines `main` over the bindings: data, points, out) run at `points`.
fn dispatch(
    gpu: &gpu::Gpu,
    src: String,
    data: &[f32],
    points: &[[f64; 3]],
) -> Result<Vec<[f32; 4]>, String> {
    let dev = &gpu.device;
    let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("form"),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    let pts: Vec<[f32; 4]> = points
        .iter()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, 0.])
        .collect();
    use wgpu::BufferUsages as B;
    let buf = |label: &str, bytes: &[u8]| {
        dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytes,
            usage: B::STORAGE,
        })
    };
    let data_b = buf("data", bytemuck::cast_slice(data));
    let pts_b = buf("points", bytemuck::cast_slice(&pts));
    let size = (points.len() * 16) as u64;
    let out = dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some("out"),
        size,
        usage: B::STORAGE | B::COPY_SRC,
        mapped_at_creation: false,
    });
    let read = dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some("read"),
        size,
        usage: B::MAP_READ | B::COPY_DST,
        mapped_at_creation: false,
    });
    let pipeline = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("form"),
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let layout = pipeline.get_bind_group_layout(0);
    let bind = dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("form"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: data_b.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: pts_b.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: out.as_entire_binding(),
            },
        ],
    });
    let mut enc = dev.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups((points.len() as u32).div_ceil(64), 1, 1);
    }
    enc.copy_buffer_to_buffer(&out, 0, &read, 0, size);
    gpu.queue.submit([enc.finish()]);
    let slice = read.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    dev.poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    let bytes = slice.get_mapped_range().map_err(|e| e.to_string())?;
    let v: Vec<f32> = bytemuck::cast_slice::<u8, f32>(&bytes).to_vec();
    Ok(v.as_chunks::<4>().0.to_vec())
}

/// Two charges' potential and a wave from a source turning in time, the second charge a part:
/// k·q₁/r₁ + k·q₂/r₂ + A·sin(κ·r₃ − ω·t).
#[allow(deprecated)] // a test form of pure numbers, for the GPU against the CPU
fn field() -> Form {
    let mut f = Form::new();
    let q1 = f.param(0, "q₁");
    let q2 = f.param(1, "q₂");
    let k = f.constant(0.7, "k");
    let x = f.axis(0);
    let y = f.axis(1);
    let z = f.axis(2);
    let dist = |f: &mut Form, c: [f64; 3]| {
        let d: Vec<usize> = [x, y, z]
            .iter()
            .zip(c)
            .map(|(&a, c)| {
                let cc = f.c(c);
                let d = f.difference(a, cc);
                f.square(d)
            })
            .collect();
        let s = f.sum(&d);
        f.sqrt(s)
    };
    let r1 = dist(&mut f, [0.6, 0.1, -0.2]);
    let r2 = dist(&mut f, [-0.5, -0.3, 0.4]);
    let r3 = dist(&mut f, [0., 1.2, 0.]);
    let e1 = f.product(&[k, q1]);
    let e1 = f.quotient(e1, r1);
    let e2 = f.product(&[k, q2]);
    let e2 = f.quotient(e2, r2);
    f.term(e2, "second charge");
    let kappa = f.c(4.);
    let w = f.c(1.3);
    let t = f.t();
    let a = f.product(&[kappa, r3]);
    let b = f.product(&[w, t]);
    let ph = f.difference(a, b);
    let s = f.sin(ph);
    let amp = f.c(0.25);
    let wave = f.product(&[amp, s]);
    // A power (of a negative base too, to a whole power), a size and an angle.
    let one = f.c(1.);
    let y2 = f.square(y);
    let base = f.sum(&[one, y2]);
    let grows = f.pow(base, z);
    let shift = f.c(0.1);
    let xs = f.difference(x, shift);
    let three = f.c(3.);
    let cube = f.pow(xs, three);
    let size = f.abs(y);
    // The angle away from its cut (the negative x axis, where ±π differ by rounding).
    let two = f.c(2.);
    let right = f.sum(&[x, two]);
    let angle = f.atan2(y, right);
    let tenth = f.c(0.1);
    // A remainder away from its jumps (x + 20 less one 10), a binomial coefficient of a
    // fractional r, a factorial and a whole part (of the given q₁, the same at every point).
    let twenty = f.c(20.);
    let far = f.sum(&[x, twenty]);
    let ten = f.c(10.);
    let left = f.remainder(far, ten);
    let half = f.c(2.5);
    let r = f.sum(&[y, half]);
    let k3 = f.c(3.);
    let ch = f.choose(r, k3);
    let four = f.c(4.);
    let fact = f.factorial(four);
    let q1x3 = f.product(&[q1, three]);
    let whole = f.floor(q1x3);
    let count = f.product(&[whole, fact]);
    // ∫ from z to y + ½ of (sin x·y + x²) dx: the integrand read again along x.
    let sx = f.sin(x);
    let sxy = f.product(&[sx, y]);
    let xx = f.square(x);
    let body = f.sum(&[sxy, xx]);
    let up = f.sum(&[y, half]);
    let area = f.definite(body, 0, z, up);
    // The root of x³ − 2 − y/4 (in x) by Newton's steps from 1.5 and by bisection in 0..3:
    // ∛(2 + y/4), moving with y.
    let x3 = f.pow(x, three);
    let two_c = f.c(2.);
    let quarter = f.c(0.25);
    let yq = f.product(&[quarter, y]);
    let rhs = f.sum(&[two_c, yq]);
    let g = f.difference(x3, rhs);
    let start = f.c(1.5);
    let newton = f.newton(g, 0, start, None);
    let (lo0, hi0) = (f.c(0.), f.c(3.));
    let bisect = f.bisect(g, 0, lo0, hi0, None);
    // ∂/∂y of the waves and powers above, and ∂²/∂x² of x³·y: built node by node.
    let wavy = f.sum(&[sxy, grows, xx]);
    let dy = f.partial(wavy, 1);
    let x3y = f.product(&[x3, y]);
    let dx = f.partial(x3y, 0);
    let dxx = f.partial(dx, 0);
    let rest = f.sum(&[
        grows, cube, size, angle, left, ch, count, area, newton, bisect, dy, dxx,
    ]);
    let rest = f.product(&[tenth, rest]);
    f.sum(&[e1, e2, wave, rest]);
    f
}

/// Points on a spiral through the box, none on a charge.
fn points(n: usize) -> Vec<[f64; 3]> {
    (0..n)
        .map(|i| {
            let s = i as f64 / n as f64;
            let a = s * 37.;
            [
                1.5 * (2. * s - 1.),
                1.4 * a.sin() * s,
                1.3 * a.cos() * (1. - s),
            ]
        })
        .collect()
}

#[test]
fn the_gpu_evaluates_a_form_and_its_gradient_as_the_cpu_does() {
    let Ok(gpu) = gpu::Gpu::headless(&gpu::Options::flat("form test")) else {
        eprintln!("no GPU: skipped");
        return;
    };
    let form = field();
    let params = [1.2, -0.8];
    for (t, second) in [(0., 1.), (2.7, 1.), (5.1, 0.)] {
        let mut weight = vec![1.; form.nodes.len()];
        for i in form.parts() {
            if let Some(w) = weight.get_mut(i) {
                *w = second;
            }
        }
        let at = At {
            t,
            here: [0.; 3],
            params: &params,
            state: &[],
            site: 0,
            weight: &weight,
            chance: universe::algebra::Chance::NONE,
        };
        let pts = points(512);
        let got = on_gpu(&gpu, &form, &at, &pts).unwrap_or_default();
        assert_eq!(got.len(), pts.len());
        let mut worst: f64 = 0.;
        for (p, g) in pts.iter().zip(&got) {
            let cpu = form.eval_grad(&At { here: *p, ..at });
            let Some((v, d)) = cpu.get(form.root).copied() else {
                panic!("no root")
            };
            let want = [v, d[0], d[1], d[2]];
            let scale = want.iter().fold(0.05_f64, |m, w| m.max(w.abs()));
            for (a, b) in g.iter().zip(want) {
                worst = worst.max((f64::from(*a) - b).abs() / scale);
            }
        }
        eprintln!("t {t}, second charge {second}: worst GPU − CPU {worst:.2e}");
        assert!(worst < 2e-3, "{worst}");
    }
}

/// Hydrogen's orbitals as the shader runs them: the program the symbolic core wrote from each
/// checked formula, run by the scene's own interpreter on the GPU, against the same program
/// and the tree on the CPU.
#[test]
fn the_gpu_runs_hydrogen_s_formulas_as_the_cpu_does() {
    let Ok(gpu) = gpu::Gpu::headless(&gpu::Options::flat("hydrogen test")) else {
        eprintln!("no GPU: skipped");
        return;
    };
    for (n, l, m) in [(1, 0, 0), (2, 1, 0), (2, 1, 1), (3, 2, -1)] {
        let Some(b) = universe::chem::orbitals::built(n, l, m) else {
            panic!("{n}{l}{m} not built")
        };
        let src = format!(
            "@group(0) @binding(0) var<storage, read> data: array<f32>;\n\
             @group(0) @binding(1) var<storage, read> pts: array<vec4<f32>>;\n\
             @group(0) @binding(2) var<storage, read_write> out: array<vec4<f32>>;\n\
             fn D(i: i32) -> f32 {{ return data[clamp(i, 0, i32(arrayLength(&data)) - 1)]; }}\n\
             {}\n\
             @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3<u32>) {{\n\
                 let i = id.x;\n\
                 if (i >= arrayLength(&out)) {{ return; }}\n\
                 out[i] = vec4<f32>(phi(pts[i].xyz), 0.0, 0.0, 0.0);\n\
             }}\n",
            universe::sym::program::wgsl("phi", 0)
        );
        let mut data = vec![(b.program.len() / 2) as f32];
        data.extend(&b.program);
        let far = b.reach.value();
        let pts: Vec<[f64; 3]> = points(512)
            .iter()
            .map(|p| p.map(|c| c * far / 1.5))
            .collect();
        let got = dispatch(&gpu, src, &data, &pts).unwrap_or_default();
        assert_eq!(got.len(), pts.len());
        let mut worst: f64 = 0.;
        let mut vals = b.book.values();
        for (p, g) in pts.iter().zip(&got) {
            for (v, c) in b.xyz.iter().zip(p) {
                if let Some(s) = vals.get_mut(usize::from(*v)) {
                    *s = *c;
                }
            }
            let tree = b.psi.eval(&vals);
            let cpu = universe::sym::program::run(&b.program, *p);
            // (The program keeps its numbers as the shader does, in f32.)
            assert!(
                (tree - cpu).abs() <= 1e-6 * b.top,
                "{n}{l}{m}: tree {tree}, program {cpu}"
            );
            worst = worst.max((f64::from(g[0]) - cpu).abs() / b.top);
        }
        eprintln!("{n}{l}{m}: worst GPU − CPU {worst:.2e} of the largest |ψ|");
        assert!(worst < 1e-4, "{n}{l}{m}: {worst}");
    }
}
