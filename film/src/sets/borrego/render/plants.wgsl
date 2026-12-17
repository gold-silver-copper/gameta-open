struct PlantOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) normal: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) colour: vec3<f32>,
    // 1 on foliage, 0 on wood.
    @location(3) leafy: f32,
};

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) a: vec4<f32>,
    @location(4) b: vec4<f32>,
    @location(5) c: vec4<f32>,
) -> PlantOut {
    var out: PlantOut;
    let w = plant_place_turned(pos, a, b, c) + plant_sway(pos, a, b, frame.wind);
    out.clip = frame.view_proj * vec4(w, 1.0);
    out.world = w;
    out.normal = plant_normal_turned(normal.xyz, b, c);
    out.colour = pow(colour.rgb, vec3(2.2)) * b.z;
    out.leafy = 1.0 - colour.a;
    return out;
}

@fragment
fn fs_main(in: PlantOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.normal);
    var colour = in.colour;
    if in.leafy > 0.5 {
        // Foliage is twigs and leaves with sky between them: the crown's far
        // side is not drawn, so a gap shows what is behind it, not the dark
        // inside of a shell.
        if !front { discard; }
        // Each patch of leaves is 2 cm across: gaps and shading while it
        // spans three pixels or more, closing as it shrinks, as a crown
        // looks solid from afar.
        let footprint = max(length(dpdx(in.world)), length(dpdy(in.world)));
        let fine = 1.0 - smoothstep(0.003, 0.0075, footprint);
        if fine > 0.0 {
            let q = in.world * 45.0;
            let leaves = 0.5 * (cell_noise(q.xy + q.z * 0.37) + cell_noise(q.zy * 1.13 + 17.0));
            if leaves < 0.45 * fine { discard; }
            colour *= mix(1.0, 0.65 + 0.5 * leaves, fine);
        }
    }
    if !front { n = -n; }
    return vec4(shade(colour, n, in.world, 0.35), 1.0);
}
