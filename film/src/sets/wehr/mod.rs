//! WEHRTECHNIK: the workings of military machines, cut away and running on the beat. Shares MASCHINE's raymarcher.

crate::sets::maschine::define_shader_film!(
    "wehr",
    125.0,
    crate::sets::maschine::DISPATCH_NO_VOL,
    None,
    ["titel", "verschluss", "gasdruck", "mg", "laufwerk", "turm", "keilverschluss", "ruecklauf", "lenkgetriebe", "motor", "geschuetzturm", "finale"]
);
