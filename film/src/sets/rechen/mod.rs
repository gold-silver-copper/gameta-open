//! RECHENMASCHINE: from the stepped drum to the relay computer. Shares MASCHINE's raymarcher.

crate::sets::maschine::define_shader_film!(
    "rechen",
    125.0,
    crate::sets::maschine::DISPATCH_NO_VOL,
    None,
    ["titel", "staffelwalze", "sprossenrad", "zehnerubertrag", "rechenschieber", "walzen", "lochkarte", "relais", "addierwerk", "trommel", "roehre", "finale"]
);
