//! EISENBAHN: the engineering of the railway. Shares MASCHINE's raymarcher.

crate::sets::maschine::define_shader_film!(
    "zug",
    125.0,
    crate::sets::maschine::DISPATCH_NO_VOL,
    None,
    ["titel", "steuerung", "bremse", "stromabnehmer", "drehgestell", "kupplung", "stellwerk", "weiche", "diesel", "signal", "radsatz", "finale"]
);
