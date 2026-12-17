// Rocks: their own colour, grained and stained, lit like the ground.
struct RockOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) normal: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec3<f32>,
    @location(3) @interpolate(perspective, centroid) local: vec3<f32>,
};

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) a: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) c: vec4<f32>,
) -> RockOut {
    var out: RockOut;
    let w = plant_place(pos, a, b);
    out.clip = frame.view_proj * vec4(w, 1.0);
    out.world = w;
    out.normal = plant_normal(normal.xyz, a, b);
    out.colour = c.rgb;
    out.local = pos * b.x;
    return out;
}

@fragment
fn fs_main(in: RockOut) -> @location(0) vec4<f32> {
    let p = in.world;
    let n = normalize(in.normal);
    let d = max(length(dpdx(p)), length(dpdy(p)));
    // Grain cells are 3 cm: gone before one shrinks under about four pixels.
    let fade = 1.0 - smoothstep(0.004, 0.01, d);
    // Grain: crystals and grit in the rock's own frame, so it stays on the
    // rock as it is seen from anywhere.
    let q = in.local;
    let grain = 0.5 * (cell_noise(q.xy * 30.0 + q.z * 13.0) + cell_noise(q.zy * 30.0 + 7.0));
    let blotch = 0.5 * (cell_noise(q.xz * 4.0 + q.y * 3.0) + cell_noise(q.zy * 2.5 + 3.0));
    var albedo = in.colour * (0.8 + 0.35 * blotch) * mix(1.0, 0.75 + 0.5 * grain, fade);
    // Desert varnish darkens and reddens what faces the sky for centuries.
    let varnish = smoothstep(0.2, 0.9, n.y) * smoothstep(0.3, 0.7, blotch);
    albedo *= mix(vec3(1.0), vec3(0.62, 0.5, 0.42), 0.6 * varnish);
    // Hollows and the rock's underside see less sky.
    let seen = 0.55 + 0.45 * (n.y * 0.5 + 0.5);
    return vec4(shade_seen(min(albedo, vec3(0.9)), n, p, 0.0, seen), 1.0);
}
