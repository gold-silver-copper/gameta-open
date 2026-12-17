//! RECHENMASCHINE: from the stepped drum to the relay computer. Shares MASCHINE's raymarcher.

crate::sets::maschine::define_shader_film!(
    "rechen",
    125.0,
    crate::sets::maschine::CORE,
    crate::sets::maschine::SHADE,
    None,
    ["titel", "staffelwalze", "sprossenrad", "zehnerubertrag", "rechenschieber", "walzen", "lochkarte", "relais", "addierwerk", "trommel", "roehre", "finale"]
);
