//! UHRMACHER: one fine watch, from the mainspring to the dial. Shares MASCHINE's raymarcher.

crate::sets::maschine::define_shader_film!(
    "uhr",
    125.0,
    crate::sets::maschine::CORE,
    crate::sets::maschine::SHADE,
    None,
    ["titel", "zugfeder", "raederwerk", "hemmung", "unruh", "tourbillon", "mondphase", "chronograph", "repetition", "aufzug", "kalender", "finale"]
);
