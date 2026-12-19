//! Rosined hair on a string.
//!
//! How hard rosin grips depends on how fast the string slides under it:
//! most at rest, falling steeply over the first centimetres a second and
//! slowly after (the curve Smith and Woodhouse measured for steady
//! sliding, 2000). The string under the hair either sticks to it, moving
//! as the hair moves, or slips against it; where both could be, it goes on
//! doing what it did (Friedlander's rule; McIntyre, Schumacher and
//! Woodhouse 1983). The corner that runs round a bowed string, and the
//! sawtooth it pulls on the bridge, come of this and nothing else.

/// The grip of rosin on a string at rest.
pub const GRIP: f32 = 1.2;

/// The grip of rosin on a string sliding at `v` m/s (0 or more), and how
/// fast it falls there (a m/s).
pub fn grip(v: f32) -> (f32, f32) {
    let (fast, slow) = ((-v / 0.01).exp(), (-v / 0.1).exp());
    (
        0.4 * fast + 0.45 * slow + 0.35,
        -40.0 * fast - 4.5 * slow,
    )
}

/// The hair on the string for a sample. `gap` is how much faster the hair
/// moves than the string's surface would with no force on it (m/s), `give`
/// how far a force moves that surface at once (m/s a newton), `press` the
/// hair's force on the string (N), `stuck` whether it held the string a
/// sample ago, `grit` how far the rosin is off its curve just here (a
/// share). The force on the string (N), whether it sticks now, and how
/// fast it slides (m/s; 0 stuck).
pub fn friction(gap: f32, give: f32, press: f32, stuck: bool, grit: f32) -> (f32, bool, f32) {
    let side = if gap < 0.0 { -1.0 } else { 1.0 };
    let d = gap.abs();
    let reach = give * press * (1.0 + grit);
    // Holding the string to the hair takes d / give.
    let holds = d <= reach * GRIP;
    if holds && stuck {
        return (side * d / give, true, 0.0);
    }
    // Sliding at u: u + reach grip(u) = d. The curve bends upward, so from
    // the right of its last crossing Newton's steps walk down to it; where
    // there is none (the string can only stick) they run out of curve.
    let mut u = d;
    let mut found = false;
    for _ in 0..16 {
        let (mu, fall) = grip(u);
        let g = u + reach * mu - d;
        let slope = 1.0 + reach * fall;
        if slope < 1e-3 {
            break;
        }
        let step = g / slope;
        u -= step;
        if u <= 0.0 {
            break;
        }
        if step.abs() < 1e-6 + 1e-5 * u {
            found = true;
            break;
        }
    }
    if found {
        let (mu, _) = grip(u);
        return (side * press * (1.0 + grit) * mu, false, side * u);
    }
    if holds {
        return (side * d / give, true, 0.0);
    }
    // (Past what the hair holds and no crossing found: the steep start of
    // the curve. It slides barely, at all the rosin's grip.)
    (side * press * (1.0 + grit) * GRIP, false, side * 1e-4)
}
