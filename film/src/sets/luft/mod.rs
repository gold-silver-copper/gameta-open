//! LUFTFAHRT: the engineering of flight. Shares MASCHINE's raymarcher.

crate::sets::maschine::define_shader_film!(
    "luft",
    125.0,
    crate::sets::maschine::CORE,
    crate::sets::maschine::SHADE,
    None,
    ["titel", "sternmotor", "propeller", "fahrwerk", "vergaser", "lader", "triebwerk", "nachbrenner", "steuerung", "kreisel", "klappen", "finale"]
);
