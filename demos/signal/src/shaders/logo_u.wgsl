// The title's settings (group 1), shared by the title and its dots.

struct Logo {
    // Shown 0..1 (assembles), the beat's flicker, spin (radians), lens.
    a: vec4<f32>,
    // Height on screen (dots above the centre), extra glow, _, _.
    b: vec4<f32>,
};

@group(1) @binding(0) var<uniform> O: Logo;
