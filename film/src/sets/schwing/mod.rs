//! SCHWINGUNG: oscillation, from the pendulum to the atom. Uses its own core/shade shaders and voice uniform feed.

crate::sets::maschine::define_shader_film!(
    "schwing",
    120.0,
    crate::sets::maschine::DISPATCH_VOL,
    Some(|which, t, length| crate::schwingung::voices(which, t, length).map(|v| [v.freq, v.amp, v.phase, v.param])),
    ["titel", "pendel", "stimmgabel", "chladni", "orgelpfeife", "fourier", "resonanz", "schwingkreis", "antenne", "laser", "atom", "gravitation"]
);
