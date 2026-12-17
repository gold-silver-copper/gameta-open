// Blended effects over the scene: trail pieces pressed into the ground and
// puffs of dust facing the eye, both lit and shadowed by the scene's light.
struct FxOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) colour: vec4<f32>,
    @location(4) @interpolate(flat) kind: i32,
};

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec4<i32>,
    @location(3) colour: vec4<f32>,
) -> FxOut {
    var out: FxOut;
    // A trail lies on the exact ground, but the drawn mesh's flat triangles stand a few
    // centimetres above it over the crests of small bumps: pulled that far towards the eye, it
    // shows over them without floating where seen from above.
    var p = pos;
    if normal.w == 0 {
        let to_eye = frame.cam.xyz - pos;
        p += to_eye * min(0.08 / max(length(to_eye), 1e-3), 0.5);
    }
    out.clip = frame.view_proj * vec4(p, 1.0);
    out.world = pos;
    out.uv = uv;
    out.normal = vec3<f32>(normal.xyz) / 127.0;
    out.colour = vec4(pow(colour.rgb, vec3(2.2)), colour.a);
    out.kind = normal.w;
    return out;
}

@fragment
fn fs_main(in: FxOut) -> @location(0) vec4<f32> {
    if in.kind == 0 {
        // A trail: u runs across it, v is how deep it is pressed. The groove is
        // darker where it is deepest, its raised edges a little lighter, and it
        // fades out softly at its sides.
        let across = in.uv.x * 2.0 - 1.0;
        let depth = in.uv.y;
        let groove = 1.0 - across * across;
        let berm = smoothstep(0.55, 1.0, abs(across));
        let albedo = in.colour.rgb * (1.0 - 0.6 * depth * groove) * (1.0 + 0.5 * depth * berm);
        let a = in.colour.a * (1.0 - smoothstep(0.75, 1.0, abs(across)));
        return vec4(shade(albedo, normalize(in.normal), in.world, 0.0), a);
    }
    if in.kind == 2 {
        // A glow: fire or a muzzle flash, giving its own light, brightest at its heart.
        let r = length(in.uv);
        let a = in.colour.a * pow(max(1.0 - r * r, 0.0), 2.0);
        if a < 0.003 { discard; }
        let hot = in.colour.rgb * (1.0 + 2.0 * max(1.0 - 2.0 * r, 0.0));
        return vec4(apply_haze(hot * 60.0 * frame.sun_colour.w, in.world), a);
    }
    // A puff: round and soft, thinnest at its rim, a little lumpy.
    let r = length(in.uv);
    let lump = 0.75 + 0.25 * cell_noise(in.uv * 2.5 + in.world.xz * 0.7);
    let a = in.colour.a * pow(max(1.0 - r * r, 0.0), 1.5) * lump;
    if a < 0.003 { discard; }
    // Lit as a soft ball: its sun side bright, its far side in its own shade, the light
    // wrapping well round as it does through dust and smoke.
    let to_eye = normalize(in.normal);
    let right = normalize(cross(vec3(0.0, 1.0, 0.0), to_eye) + vec3(1e-4, 0.0, 0.0));
    let up = cross(to_eye, right);
    let ball = normalize(right * in.uv.x + up * in.uv.y + to_eye * sqrt(max(1.0 - r * r, 0.05)));
    let n = normalize(mix(normalize(frame.sun_dir.xyz + vec3(0.0, 0.6, 0.0)), ball, 0.7));
    let lit = shade(in.colour.rgb, n, in.world, 0.6);
    return vec4(lit, a);
}
