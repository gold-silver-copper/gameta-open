// Scene 06's surfaces for the splatter: 0 Möbius's strip, 1 and 2 the bug
// (body, head) walking its middle line, 3 Klein's bottle (cut by a plane
// at x = P(10)), 4 the sphere turning inside out (P(11): 0 outside out,
// 1 inside out).

const M06_PI: f32 = 3.14159265;
const M06_TAU: f32 = 6.2831853;


fn m06_mob(a: f32, v: f32) -> vec3<f32> {
    let r = 1.0 + v * cos(a * 0.5);
    return vec3<f32>(r * cos(a), v * sin(a * 0.5), r * sin(a));
}

fn m06_mob_frame(a: f32) -> mat3x3<f32> {
    let e = 1e-3;
    let tg = normalize(m06_mob(a + e, 0.0) - m06_mob(a - e, 0.0));
    let sd = normalize(m06_mob(a, e) - m06_mob(a, -e));
    let n = normalize(cross(tg, sd));
    return mat3x3<f32>(tg, sd, n);
}

// The Klein bottle's classic immersion (u in 0..pi, v in 0..2pi).
fn m06_klein(u: f32, v: f32) -> vec3<f32> {
    let cu = cos(u);
    let su = sin(u);
    let cv = cos(v);
    let sv = sin(v);
    let c2 = cu * cu;
    let c3 = c2 * cu;
    let c4 = c2 * c2;
    let c5 = c4 * cu;
    let c6 = c4 * c2;
    let c7 = c6 * cu;
    let x = -2.0 / 15.0 * cu * (3.0 * cv - 30.0 * su + 90.0 * c4 * su - 60.0 * c6 * su + 5.0 * cu * cv * su);
    let y = -1.0 / 15.0 * su * (3.0 * cv - 3.0 * c2 * cv - 48.0 * c4 * cv + 48.0 * c6 * cv - 60.0 * su + 5.0 * cu * cv * su - 5.0 * c3 * cv * su - 80.0 * c5 * cv * su + 80.0 * c7 * cv * su);
    let z = 2.0 / 15.0 * (3.0 + 5.0 * cu * su) * sv;
    return vec3<f32>(x, -y, z);
}

// The eversion: the poles pass through each other while the belt, folded
// into eight corrugations that turn as it goes, keeps the surface smooth.
fn m06_evert(u: f32, v: f32, tau: f32) -> vec3<f32> {
    let th = u * M06_TAU;
    let ph = v * M06_PI;
    let c = cos(M06_PI * tau);
    let s = sin(M06_PI * tau);
    let a = pow(s, 0.8) * 0.36;
    let w = sin(ph) * sin(ph);
    let n = 8.0;
    let twist = th + 0.5 * s * cos(ph) * sin(ph) * 2.0 / n;
    let k = n * twist + M06_PI * tau;
    let rho = sin(ph) * (1.0 + 2.2 * a * w * cos(k) * cos(ph)) * (1.0 - 0.18 * s);
    let y = c * cos(ph) + a * w * sin(k) * 0.9;
    return vec3<f32>(rho * cos(twist), y, rho * sin(twist));
}

fn surf(kind: u32, u: f32, v: f32) -> vec4<f32> {
    switch kind {
        case 0u: {
            return vec4<f32>(m06_mob(u * M06_TAU, (v - 0.5) * 0.84), 1.0);
        }
        case 1u, 2u: {
            // the bug: an ellipsoid body and a head, on the strip's face
            let a = P(9u);
            let f = m06_mob_frame(a);
            let c = m06_mob(a, 0.0);
            let lon = u * M06_TAU;
            let lat = (v - 0.5) * M06_PI;
            let sp = vec3<f32>(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
            var p: vec3<f32>;
            if (kind == 1u) {
                let q = sp * vec3<f32>(0.17, 0.09, 0.065);
                p = c + f[0] * q.x + f[1] * q.y + f[2] * (q.z + 0.07);
            } else {
                let q = sp * 0.055;
                p = c + f[0] * (q.x + 0.19) + f[1] * q.y + f[2] * (q.z + 0.08);
            }
            return vec4<f32>(p, 1.0);
        }
        case 3u: {
            let p = (m06_klein(u * M06_PI, v * M06_TAU) + vec3<f32>(-0.15, 2.1, 0.0)) * 0.62;
            let q = vec3<f32>(p.x, p.y, p.z);
            if (q.z > P(10u)) { return vec4<f32>(q, -1.0); }
            return vec4<f32>(q, 1.0);
        }
        default: {
            return vec4<f32>(m06_evert(u, v, P(11u)) * 1.05, 1.0);
        }
    }
}
