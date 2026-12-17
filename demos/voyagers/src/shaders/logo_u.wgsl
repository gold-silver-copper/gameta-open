// The title's settings (group 1), shared by the title and its dots.

struct Logo {
    // Shown 0..1 (assembles), kick, spin (radians), lens (screen size).
    a: vec4<f32>,
    // Height on screen (dots above the centre), unused.
    b: vec4<f32>,
};

@group(1) @binding(0) var<uniform> O: Logo;
