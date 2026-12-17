//! UNTERWASSER: the engineering of the deep. Shares MASCHINE's raymarcher.

crate::sets::maschine::define_shader_film!(
    "tauch",
    125.0,
    crate::sets::maschine::CORE,
    crate::sets::maschine::SHADE,
    None,
    ["titel", "druckkoerper", "tauchzellen", "tiefenruder", "antrieb", "schnorchel", "sehrohr", "kreisel", "torpedo", "sonar", "luke", "finale"]
);
