//! Procedural low-poly aircraft by category, at their real sizes (metres in
//! the model's frame: right, up, forward, the fuselage's centre at 0), and
//! their lights: navigation lights (red on the left wingtip, green on the
//! right, white on the tail), white strobes, red beacons and landing
//! lights. Every type is built from the same blocks: a lofted fuselage,
//! foil-section wings, tails and pylons, nacelles, propellers and rotors.

use super::model::{Face, Mesh, Vertex, foil, ring};
use glam::DVec3;

/// What kind of aircraft a model shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    /// A320 or 737-like: twin engines under the wings.
    NarrowBody,
    /// 777 or A350-like: bigger, twin big engines.
    WideBody,
    /// CRJ-like: engines on the rear fuselage, a T-tail.
    RegionalJet,
    /// ATR or Dash 8-like: a high wing, two propellers, a T-tail.
    Turboprop,
    /// Challenger-like: small, rear engines, a T-tail.
    BusinessJet,
    /// Fuselage, tail boom, main rotor and skids.
    Helicopter,
    /// Cessna 172-like: a high wing, one propeller, fixed gear.
    Light,
}

use Category::*;

/// ICAO type designators that prefixes don't sort right (checked first).
const TYPES: &[(&str, Category)] = &[
    // Airbus narrow-bodies (the other A3xx are wide).
    ("A318", NarrowBody),
    ("A319", NarrowBody),
    ("A320", NarrowBody),
    ("A321", NarrowBody),
    ("A19N", NarrowBody),
    ("A20N", NarrowBody),
    ("A21N", NarrowBody),
    ("BCS1", NarrowBody),
    ("BCS3", NarrowBody),
    ("C919", NarrowBody),
    ("B712", NarrowBody),
    ("MD90", NarrowBody),
    ("T204", NarrowBody),
    ("MD11", WideBody),
    ("DC10", WideBody),
    ("L101", WideBody),
    ("IL96", WideBody),
    ("IL76", WideBody),
    ("A124", WideBody),
    ("A225", WideBody),
    ("C17", WideBody),
    ("C5M", WideBody),
    ("K35R", NarrowBody),
    ("E3TF", NarrowBody),
    ("P8", NarrowBody),
    ("B461", RegionalJet),
    ("B462", RegionalJet),
    ("B463", RegionalJet),
    ("RJ70", RegionalJet),
    ("RJ85", RegionalJet),
    ("RJ1H", RegionalJet),
    ("F70", RegionalJet),
    ("F100", RegionalJet),
    ("SU95", RegionalJet),
    ("AJ27", RegionalJet),
    ("C130", Turboprop),
    ("C30J", Turboprop),
    ("BE20", Turboprop),
    ("BE30", Turboprop),
    ("BE9L", Turboprop),
    ("B350", Turboprop),
    ("B190", Turboprop),
    ("DHC6", Turboprop),
    ("DHC7", Turboprop),
    ("SF34", Turboprop),
    ("SB20", Turboprop),
    ("D328", Turboprop),
    ("E120", Turboprop),
    ("F50", Turboprop),
    ("L410", Turboprop),
    ("P180", Turboprop),
    ("H25B", BusinessJet),
    ("PC24", BusinessJet),
    ("F2TH", BusinessJet),
    ("F900", BusinessJet),
    ("G280", BusinessJet),
    ("GALX", BusinessJet),
    ("ASTR", BusinessJet),
    ("PRM1", BusinessJet),
    ("BE40", BusinessJet),
    ("HDJT", BusinessJet),
    ("EA50", BusinessJet),
    ("SF50", BusinessJet),
    ("PC12", Light),
    ("C208", Light),
    ("C72R", Light),
    ("B06", Helicopter),
    ("B06T", Helicopter),
    ("B212", Helicopter),
    ("B407", Helicopter),
    ("B412", Helicopter),
    ("B429", Helicopter),
    ("B430", Helicopter),
    ("B505", Helicopter),
    ("B47G", Helicopter),
    ("UH1", Helicopter),
    ("UH1Y", Helicopter),
    ("H47", Helicopter),
    ("CH47", Helicopter),
    ("H53", Helicopter),
    ("H53S", Helicopter),
    ("H64", Helicopter),
    ("NH90", Helicopter),
    ("EH10", Helicopter),
    ("H500", Helicopter),
    ("H160", Helicopter),
    ("H60", Helicopter),
    ("V22", Turboprop),
];

/// Then the first prefix that matches (longer ones first where they
/// overlap).
const PREFIXES: &[(&str, Category)] = &[
    ("B73", NarrowBody),
    ("B3", NarrowBody), // B37M, B38M, B39M, B3XM
    ("B75", NarrowBody),
    ("B72", NarrowBody),
    ("MD8", NarrowBody),
    ("A3", WideBody), // A30x, A33x, A34x, A35x, A38x (A31x/A32x listed)
    ("B74", WideBody),
    ("B76", WideBody),
    ("B77", WideBody),
    ("B78", WideBody),
    ("CRJ", RegionalJet),
    ("E13", RegionalJet),
    ("E14", RegionalJet),
    ("E17", RegionalJet),
    ("E19", RegionalJet),
    ("E29", RegionalJet),
    ("E35", RegionalJet),
    ("E45", RegionalJet),
    ("E75", RegionalJet),
    ("AT4", Turboprop),
    ("AT7", Turboprop),
    ("DH8", Turboprop),
    ("JS3", Turboprop),
    ("JS4", Turboprop),
    ("SW", Turboprop),
    ("GLF", BusinessJet),
    ("GL5", BusinessJet),
    ("GL6", BusinessJet),
    ("GL7", BusinessJet),
    ("GLE", BusinessJet), // GLEX
    ("CL3", BusinessJet),
    ("CL6", BusinessJet),
    ("C5", BusinessJet), // Citations C500..C56X
    ("C6", BusinessJet),
    ("C7", BusinessJet),
    ("C25", BusinessJet),
    ("E5", BusinessJet), // E50P, E55P, E545, E550
    ("LJ", BusinessJet),
    ("FA", BusinessJet),
    ("R2", Helicopter), // R22
    ("R4", Helicopter), // R44
    ("R6", Helicopter), // R66
    ("EC", Helicopter),
    ("AS3", Helicopter),
    ("AS5", Helicopter),
    ("AS6", Helicopter),
    ("A1", Helicopter), // A109, A119, A139, A169, A189 (A124 listed)
    ("S7", Helicopter), // S76, S70
    ("S9", Helicopter), // S92
    ("S6", Helicopter),
    ("MD5", Helicopter),
    ("MD6", Helicopter),
    ("H1", Helicopter),
    ("H2", Helicopter),
    ("H6", Helicopter),
    ("C1", Light), // C150..C195 (C130 listed)
    ("C2", Light), // C205..C210
    ("C3", Light), // C303..C340
    ("C4", Light), // C402..C441
    ("P28", Light),
    ("P32", Light),
    ("P46", Light),
    ("PA", Light),
    ("SR2", Light),
    ("S22T", Light),
    ("DA", Light),
    ("DV2", Light),
    ("M20", Light),
    ("BE", Light), // Bonanzas and Barons (the King Airs listed)
    ("TBM", Light),
    ("RV", Light),
    ("AA5", Light),
    ("G115", Light),
];

impl Category {
    pub const ALL: [Category; 7] = [
        NarrowBody,
        WideBody,
        RegionalJet,
        Turboprop,
        BusinessJet,
        Helicopter,
        Light,
    ];

    /// From an ICAO type designator (`B738`, `A20N`, `C172`, `EC35`), by a
    /// list of known types and then prefixes; `None` if it is none of
    /// them.
    pub fn from_icao_type(t: &str) -> Option<Category> {
        let t = t.trim().to_ascii_uppercase();
        if t.is_empty() {
            return None;
        }
        TYPES
            .iter()
            .find(|(k, _)| *k == t)
            .or_else(|| PREFIXES.iter().find(|(k, _)| t.starts_with(k)))
            .map(|&(_, c)| c)
    }

    /// From an ADS-B emitter category (`A1`..`A7`, `B1`..`B7`): light,
    /// small, large, high-vortex large, heavy, rotorcraft, ultralight.
    /// `None` for no information, high-performance (fighters), gliders,
    /// balloons, drones and ground vehicles: none of the models fits them.
    pub fn from_adsb_category(c: &str) -> Option<Category> {
        match c.trim().to_ascii_uppercase().as_str() {
            "A1" | "B4" => Some(Light),
            "A2" => Some(BusinessJet),
            "A3" | "A4" => Some(NarrowBody),
            "A5" => Some(WideBody),
            "A7" => Some(Helicopter),
            _ => None,
        }
    }

    /// Its mesh and lights, with `tail` (linear) on the fin.
    pub fn design(self, tail: [f32; 3]) -> Design {
        let mut d = Design {
            mesh: Mesh(Vec::new()),
            lights: Vec::new(),
            tail,
        };
        match self {
            NarrowBody => d.jet(&Jet::NARROW),
            WideBody => d.jet(&Jet::WIDE),
            RegionalJet => d.jet(&Jet::REGIONAL),
            BusinessJet => d.jet(&Jet::BUSINESS),
            Turboprop => d.turboprop(),
            Light => d.light_aircraft(),
            Helicopter => d.helicopter(),
        }
        d
    }
}

/// How a light shines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    /// Always on (navigation lights).
    Steady,
    /// A double white flash about once a second.
    Strobe,
    /// A red flash once a second.
    Beacon,
    /// Forward, bright, while the landing lights are on.
    Landing,
}

/// A light on a model: where (model metres), its colour (linear, its
/// strength at night; above 1 blooms), its size (m), how it shines, and
/// its phase (s) in its flash cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub pos: DVec3,
    pub colour: [f32; 3],
    pub size_m: f32,
    pub glow: Glow,
    pub phase: f32,
}

/// An aircraft's triangles and lights.
pub struct Design {
    pub mesh: Mesh,
    pub lights: Vec<Light>,
    tail: [f32; 3],
}

const WHITE: [f32; 3] = [0.82, 0.84, 0.86];
const BELLY: [f32; 3] = [0.6, 0.62, 0.65];
const GREY: [f32; 3] = [0.35, 0.37, 0.4];
const METAL: [f32; 3] = [0.55, 0.56, 0.58];
const DARK: [f32; 3] = [0.04, 0.04, 0.05];
const GLASS: [f32; 3] = [0.05, 0.06, 0.08];
/// The tail colour if the caller picks none.
pub const TAIL: [f32; 3] = [0.08, 0.2, 0.55];

const RED: [f32; 3] = [6.0, 0.25, 0.15];
const GREEN: [f32; 3] = [0.2, 6.0, 1.2];
const LAMP: [f32; 3] = [4.0, 4.0, 3.8];
const STROBE: [f32; 3] = [40.0, 40.0, 44.0];
const BEACON: [f32; 3] = [18.0, 0.8, 0.4];
const LANDING: [f32; 3] = [30.0, 29.0, 26.0];

/// A jet's main dimensions (m, degrees).
struct Jet {
    length: f64,
    /// Fuselage radius.
    r: f64,
    nose: f64,
    /// The tapering tail cone.
    cone: f64,
    span: f64,
    /// Root and tip chords, the root's leading edge (forward of centre),
    /// leading-edge sweep, dihedral.
    root: f64,
    tip: f64,
    wing_f: f64,
    sweep: f64,
    dihedral: f64,
    /// Winglet height (0: none).
    winglet: f64,
    engines: Engines,
    /// Tailplane span, root chord; fin height above the fuselage, root
    /// chord; a T-tail.
    h_span: f64,
    h_root: f64,
    fin: f64,
    fin_root: f64,
    t_tail: bool,
}

enum Engines {
    /// Under the wings at `x` (m from the centreline), nacelle radius,
    /// length.
    Wing { x: f64, r: f64, len: f64 },
    /// On the rear fuselage, nacelle radius, length.
    Rear { r: f64, len: f64 },
}

impl Jet {
    /// A320-200: 37.6 m long, 35.8 m span with its sharklets.
    const NARROW: Jet = Jet {
        length: 37.6,
        r: 1.98,
        nose: 5.5,
        cone: 11.0,
        span: 34.1,
        root: 6.6,
        tip: 1.6,
        wing_f: 3.5,
        sweep: 27.0,
        dihedral: 5.0,
        winglet: 2.4,
        engines: Engines::Wing {
            x: 5.75,
            r: 1.1,
            len: 4.4,
        },
        h_span: 12.45,
        h_root: 3.6,
        fin: 5.9,
        fin_root: 5.8,
        t_tail: false,
    };
    /// 777-300ER: 73.9 m long, 64.8 m span.
    const WIDE: Jet = Jet {
        length: 73.9,
        r: 3.1,
        nose: 9.0,
        cone: 19.0,
        span: 64.8,
        root: 13.5,
        tip: 3.0,
        wing_f: 7.0,
        sweep: 33.0,
        dihedral: 6.0,
        winglet: 0.0,
        engines: Engines::Wing {
            x: 9.6,
            r: 2.0,
            len: 7.3,
        },
        h_span: 21.5,
        h_root: 6.5,
        fin: 9.3,
        fin_root: 9.5,
        t_tail: false,
    };
    /// CRJ900: 36.2 m long, 24.9 m span.
    const REGIONAL: Jet = Jet {
        length: 36.2,
        r: 1.35,
        nose: 4.0,
        cone: 8.0,
        span: 24.0,
        root: 4.6,
        tip: 1.2,
        wing_f: 1.5,
        sweep: 26.0,
        dihedral: 3.0,
        winglet: 1.2,
        engines: Engines::Rear { r: 0.72, len: 3.4 },
        h_span: 8.5,
        h_root: 2.4,
        fin: 4.3,
        fin_root: 4.2,
        t_tail: true,
    };
    /// Challenger 350: 20.9 m long, 21 m span.
    const BUSINESS: Jet = Jet {
        length: 20.9,
        r: 1.09,
        nose: 3.2,
        cone: 5.5,
        span: 20.0,
        root: 3.6,
        tip: 1.1,
        wing_f: 0.6,
        sweep: 28.0,
        dihedral: 3.0,
        winglet: 1.3,
        engines: Engines::Rear { r: 0.6, len: 3.0 },
        h_span: 6.6,
        h_root: 1.9,
        fin: 3.0,
        fin_root: 3.3,
        t_tail: true,
    };
}

/// A wing's section: its leading edge, chord, thickness and which way the
/// thickness points (up for wings, right for fins).
type Section = (DVec3, f64, f64, DVec3);

impl Design {
    fn solid(&mut self, sections: &[Section], colour: [f32; 3]) {
        let polys: Vec<Vec<DVec3>> = sections
            .iter()
            .map(|&(le, c, t, across)| foil(le, -DVec3::Z, c, across, t))
            .collect();
        self.mesh.sweep(&polys, |_| colour);
    }

    /// A surface from `root` to `tip`, and its mirror image to the left.
    fn pair(&mut self, sections: &[Section], colour: [f32; 3]) {
        self.solid(sections, colour);
        let m: Vec<Section> = sections
            .iter()
            .map(|&(p, c, t, a)| (flip(p), c, t, flip(a)))
            .collect();
        self.solid(&m, colour);
    }

    fn light(&mut self, pos: DVec3, colour: [f32; 3], size_m: f32, glow: Glow, phase: f32) {
        self.lights.push(Light {
            pos,
            colour,
            size_m,
            glow,
            phase,
        });
    }

    /// Navigation lights and strobes at the wingtips (`tip`: the right
    /// one), the white tail light and a strobe at `tail`.
    fn wingtip_lights(&mut self, tip: DVec3, tail: DVec3) {
        self.light(flip(tip), RED, 0.25, Glow::Steady, 0.0);
        self.light(tip, GREEN, 0.25, Glow::Steady, 0.0);
        let back = DVec3::new(0.0, 0.0, -0.4);
        self.light(flip(tip) + back, STROBE, 0.35, Glow::Strobe, 0.0);
        self.light(tip + back, STROBE, 0.35, Glow::Strobe, 0.0);
        self.light(tail, LAMP, 0.25, Glow::Steady, 0.0);
        self.light(
            tail + DVec3::new(0.0, 0.0, -0.2),
            STROBE,
            0.3,
            Glow::Strobe,
            0.0,
        );
    }

    /// Red beacons on top and under the fuselage at `f`, half a second
    /// apart.
    fn beacons(&mut self, f: f64, top: f64, bottom: f64) {
        self.light(
            DVec3::new(0.0, top + 0.1, f),
            BEACON,
            0.3,
            Glow::Beacon,
            0.0,
        );
        self.light(
            DVec3::new(0.0, bottom - 0.1, f),
            BEACON,
            0.3,
            Glow::Beacon,
            0.5,
        );
    }

    /// A fuselage of `length` and radius `r` (half-width `r * w`), nose
    /// and tail cone lengths, the tail cone swept up by `lift` of the
    /// radius; the cockpit windows in the nose; white over a grey belly.
    fn fuselage(&mut self, length: f64, r: f64, w: f64, nose: f64, cone: f64, lift: f64) {
        let (back, front) = (-length / 2.0, length / 2.0);
        // (forward, up, radius) from the tail to the nose.
        let rings = [
            (back, r * lift, 0.1),
            (back + cone * 0.45, r * lift * 0.5, 0.55),
            (back + cone, 0.0, 1.0),
            (front - nose, 0.0, 1.0),
            (front - nose * 0.6, -0.03 * r, 0.93),
            (front - nose * 0.3, -0.1 * r, 0.7),
            (front - nose * 0.1, -0.2 * r, 0.38),
            (front, -0.25 * r, 0.04),
        ];
        let sides = 16;
        let polys: Vec<Vec<DVec3>> = rings
            .iter()
            .map(|&(f, u, k)| {
                ring(
                    DVec3::new(0.0, u, f),
                    DVec3::X * r * w * k,
                    DVec3::Y * r * k,
                    sides,
                )
            })
            .collect();
        self.mesh.sweep(&polys, |face| match face {
            Face::Side(4, k) if (2..=5).contains(&k) => GLASS,
            Face::Side(_, k) if (10..=13).contains(&k) => BELLY,
            _ => WHITE,
        });
        // The cabin's row of windows, a dark band on each side, on the
        // first facet up from the side (`sides` round, a corner at +x).
        let (y, th) = (0.25 * r, std::f64::consts::TAU / sides as f64);
        let x = r * w * (1.0 - (1.0 - th.cos()) * y / (r * th.sin())) + 0.015;
        for s in [1.0, -1.0] {
            let band = |f: f64| {
                let c = DVec3::new(x * s, y, f);
                vec![
                    c + DVec3::new(0.03, -0.08, 0.0),
                    c + DVec3::new(0.03, 0.08, 0.0),
                    c + DVec3::new(-0.03, 0.08, 0.0),
                    c + DVec3::new(-0.03, -0.08, 0.0),
                ]
            };
            self.mesh
                .sweep(&[band(back + cone + 0.5), band(front - nose - 0.3)], |_| {
                    GLASS
                });
        }
    }

    /// A nacelle along forward from `centre`, radius `r`, `len` long: a
    /// dark intake, a grey cowl, an exhaust cone.
    fn nacelle(&mut self, centre: DVec3, r: f64, len: f64) {
        let rings = [
            (-len * 0.5, 0.62),
            (-len * 0.3, 0.88),
            (len * 0.3, 1.0),
            (len * 0.48, 1.0),
            (len * 0.5, 0.9),
        ];
        let polys: Vec<Vec<DVec3>> = rings
            .iter()
            .map(|&(f, k)| {
                ring(
                    centre + DVec3::Z * f,
                    DVec3::X * r * k,
                    DVec3::Y * r * k,
                    12,
                )
            })
            .collect();
        self.mesh.sweep(&polys, |face| match face {
            Face::End => DARK,
            Face::Side(3, _) => METAL,
            _ => GREY,
        });
        // The exhaust cone.
        let tail = centre - DVec3::Z * len * 0.5;
        let cone = [
            ring(
                tail + DVec3::Z * 0.1,
                DVec3::X * r * 0.45,
                DVec3::Y * r * 0.45,
                8,
            ),
            ring(
                tail - DVec3::Z * r * 0.7,
                DVec3::X * r * 0.05,
                DVec3::Y * r * 0.05,
                8,
            ),
        ];
        self.mesh.sweep(&cone, |_| METAL);
    }

    /// A propeller of `blades` at `hub` facing forward, `radius` m, with a
    /// spinner; turned by `turn` (radians).
    fn propeller(&mut self, hub: DVec3, radius: f64, blades: usize, turn: f64) {
        let spinner = [
            ring(
                hub - DVec3::Z * radius * 0.12,
                DVec3::X * radius * 0.13,
                DVec3::Y * radius * 0.13,
                8,
            ),
            ring(
                hub + DVec3::Z * radius * 0.05,
                DVec3::X * radius * 0.11,
                DVec3::Y * radius * 0.11,
                8,
            ),
            ring(
                hub + DVec3::Z * radius * 0.2,
                DVec3::X * radius * 0.01,
                DVec3::Y * radius * 0.01,
                8,
            ),
        ];
        self.mesh.sweep(&spinner, |_| WHITE);
        for b in 0..blades {
            let a = turn + b as f64 / blades as f64 * std::f64::consts::TAU;
            let out = DVec3::new(a.cos(), a.sin(), 0.0);
            let side = DVec3::new(-a.sin(), a.cos(), 0.0);
            // A blade: a foil out from the hub, its chord across the disc,
            // pitched a little.
            let chord = (radius * 0.12).max(0.12);
            let back = (-side + DVec3::Z * 0.4).normalize();
            let across = back.cross(out);
            let polys: Vec<Vec<DVec3>> = [(0.08, 1.0), (0.6, 1.1), (1.0, 0.5)]
                .iter()
                .map(|&(k, c)| {
                    let le = hub + out * radius * k - back * chord * c * 0.5;
                    foil(le, back, chord * c, across, chord * c * 0.15)
                })
                .collect();
            self.mesh.sweep(&polys, |_| DARK);
        }
    }

    /// A wheel at `centre` (its axle across), radius `r`.
    fn wheel(&mut self, centre: DVec3, r: f64) {
        let w = r * 0.45;
        let tyre = [
            ring(
                centre - DVec3::X * w,
                DVec3::Y * r * 0.7,
                DVec3::Z * r * 0.7,
                10,
            ),
            ring(centre - DVec3::X * w * 0.6, DVec3::Y * r, DVec3::Z * r, 10),
            ring(centre + DVec3::X * w * 0.6, DVec3::Y * r, DVec3::Z * r, 10),
            ring(
                centre + DVec3::X * w,
                DVec3::Y * r * 0.7,
                DVec3::Z * r * 0.7,
                10,
            ),
        ];
        self.mesh.sweep(&tyre, |_| DARK);
    }

    /// Tricycle gear under a fuselage of radius `r` (its axis at height
    /// 0): the nose leg at `nose` forward, the main legs at `main` forward,
    /// `track` either side, the tyres' bottoms `depth` under the belly.
    fn gear(&mut self, r: f64, nose: f64, main: f64, track: f64, depth: f64) {
        let wheel = (depth * 0.32).clamp(0.25, 0.7);
        let low = -r - depth + wheel;
        for (x, z, w) in [
            (0.0, nose, wheel * 0.75),
            (track, main, wheel),
            (-track, main, wheel),
        ] {
            let top = DVec3::new(x * 0.85, -r * 0.7, z);
            let axle = DVec3::new(x, low + (wheel - w), z);
            self.strut(top, axle, (wheel * 0.18).max(0.06), METAL);
            for s in [1.0, -1.0] {
                self.wheel(axle + DVec3::X * s * w * 0.55, w);
            }
        }
    }

    /// A strut (a thin round bar) from `a` to `b`.
    fn strut(&mut self, a: DVec3, b: DVec3, r: f64, colour: [f32; 3]) {
        let d = (b - a).normalize_or(DVec3::Y);
        let (u, v) = d.any_orthonormal_pair();
        let bar = [ring(a, u * r, v * r, 6), ring(b, u * r, v * r, 6)];
        self.mesh.sweep(&bar, |_| colour);
    }

    /// A fin from the fuselage top at `base` (up, forward of its leading
    /// edge), `height`, root chord, sweep.
    fn fin(&mut self, base: (f64, f64), height: f64, root: f64, tip: f64, sweep: f64) -> DVec3 {
        let (u, f) = base;
        let top = DVec3::new(0.0, u + height, f - height * sweep.to_radians().tan());
        let t = root * 0.1;
        let tail = self.tail;
        self.solid(
            &[
                (
                    DVec3::new(0.0, u - 0.6, f + 0.6 * sweep.to_radians().tan()),
                    root,
                    t,
                    DVec3::X,
                ),
                (top, tip, t * 0.7, DVec3::X),
            ],
            tail,
        );
        top
    }

    fn jet(&mut self, j: &Jet) {
        let half = j.length / 2.0;
        self.fuselage(j.length, j.r, 1.0, j.nose, j.cone, 0.55);
        // The wing: low, swept, the root inside the fuselage.
        let semi = j.span / 2.0;
        let x0 = j.r * 0.4;
        let u0 = -j.r * 0.55;
        let tan_s = j.sweep.to_radians().tan();
        let tan_d = j.dihedral.to_radians().tan();
        let wing_at = |x: f64| {
            let k = ((x - x0) / (semi - x0)).clamp(0.0, 1.0);
            let le = DVec3::new(x, u0 + (x - x0) * tan_d, j.wing_f - (x - x0) * tan_s);
            (le, j.root + (j.tip - j.root) * k)
        };
        let (root_le, root_c) = wing_at(x0);
        // A kink a third of the way out: the trailing edge straight
        // inboard, as most airliners have.
        let kink_x = x0 + (semi - x0) * 0.35;
        let (kink_le, _) = wing_at(kink_x);
        let kink_c = (root_c - (root_le.z - kink_le.z)).max(j.tip * 1.3);
        let (tip_le, tip_c) = wing_at(semi);
        let th = |c: f64| c * 0.11;
        self.pair(
            &[
                (root_le, root_c, th(root_c), DVec3::Y),
                (kink_le, kink_c, th(kink_c), DVec3::Y),
                (tip_le, tip_c, th(tip_c) * 0.8, DVec3::Y),
            ],
            WHITE,
        );
        let mut tip_light = tip_le + DVec3::new(0.1, 0.0, -tip_c * 0.3);
        if j.winglet > 0.0 {
            let base = tip_le + DVec3::new(-0.05, 0.0, 0.0);
            let top = base + DVec3::new(j.winglet * 0.25, j.winglet, -j.winglet * 0.6);
            self.pair(
                &[
                    (base, tip_c, tip_c * 0.1, DVec3::X),
                    (top, tip_c * 0.45, tip_c * 0.05, DVec3::X),
                ],
                self.tail,
            );
            tip_light = tip_le + DVec3::new(0.15, 0.0, -tip_c * 0.15);
        }
        // Engines.
        match j.engines {
            Engines::Wing { x, r, len } => {
                let (le, _) = wing_at(x);
                let centre = DVec3::new(x, le.y - r - 0.25, le.z + len * 0.25);
                for c in [centre, flip(centre)] {
                    self.nacelle(c, r, len);
                }
                let pylon = |s: f64| {
                    [
                        (
                            DVec3::new(x * s, centre.y + r * 0.6, centre.z + len * 0.2),
                            len * 0.85,
                            r * 0.3,
                            DVec3::X,
                        ),
                        (
                            DVec3::new(x * s, le.y + 0.2, le.z + 0.2),
                            len * 0.75,
                            r * 0.3,
                            DVec3::X,
                        ),
                    ]
                };
                self.solid(&pylon(1.0), WHITE);
                self.solid(&pylon(-1.0), WHITE);
            }
            Engines::Rear { r, len } => {
                let centre = DVec3::new(j.r + r * 1.15, j.r * 0.35, -half + j.cone + len * 0.2);
                for c in [centre, flip(centre)] {
                    self.nacelle(c, r, len);
                }
                self.pair(
                    &[
                        (
                            DVec3::new(j.r * 0.5, centre.y, centre.z + len * 0.15),
                            len * 0.6,
                            r * 0.35,
                            DVec3::Y,
                        ),
                        (
                            DVec3::new(centre.x, centre.y, centre.z + len * 0.15),
                            len * 0.6,
                            r * 0.35,
                            DVec3::Y,
                        ),
                    ],
                    WHITE,
                );
            }
        }
        // The tail.
        let fin_base = (j.r * 0.75, -half + j.cone * 0.25 + j.fin_root);
        let fin_sweep = if j.t_tail { 38.0 } else { 36.0 };
        let fin_top = self.fin(fin_base, j.fin, j.fin_root, j.fin_root * 0.4, fin_sweep);
        let h_tan = 32f64.to_radians().tan();
        let (hu, hf) = if j.t_tail {
            (fin_top.y, fin_top.z + j.h_root * 0.2)
        } else {
            (j.r * 0.35, -half + j.cone * 0.35 + j.h_root)
        };
        let hs = j.h_span / 2.0;
        self.pair(
            &[
                (DVec3::new(0.0, hu, hf), j.h_root, j.h_root * 0.1, DVec3::Y),
                (
                    DVec3::new(hs, hu + hs * 0.08, hf - hs * h_tan),
                    j.h_root * 0.4,
                    j.h_root * 0.04,
                    DVec3::Y,
                ),
            ],
            if j.t_tail { self.tail } else { WHITE },
        );
        // Lights.
        self.wingtip_lights(tip_light, DVec3::new(0.0, j.r * 0.55, -half - 0.05));
        self.beacons(j.wing_f - root_c * 0.5, j.r, -j.r);
        for s in [1.0, -1.0] {
            self.light(
                DVec3::new(
                    s * (j.r + 1.0),
                    u0 + 0.05,
                    j.wing_f + 0.1 - (j.r + 1.0 - x0) * tan_s,
                ),
                LANDING,
                0.5,
                Glow::Landing,
                0.0,
            );
        }
        self.light(
            DVec3::new(0.0, -j.r - 0.4, half - j.nose * 1.2),
            LANDING,
            0.4,
            Glow::Landing,
            0.0,
        );
        // The gear, down: the nose leg under the cockpit, the mains just
        // behind the wing's root.
        self.gear(
            j.r,
            half - j.nose * 1.1,
            j.wing_f - root_c * 0.62,
            j.r * 1.15,
            j.r * 0.8,
        );
    }

    /// ATR 72-600: 27.2 m long, 27.05 m span, a high wing, six-bladed
    /// propellers 3.93 m across, a T-tail.
    fn turboprop(&mut self) {
        let (length, r) = (27.2, 1.35);
        let half = length / 2.0;
        self.fuselage(length, r, 1.06, 3.8, 8.0, 0.6);
        let semi = 27.05 / 2.0;
        let u0 = r * 0.88;
        let wing = [
            (DVec3::new(0.0, u0, 1.6), 2.6, 0.34, DVec3::Y),
            (DVec3::new(5.0, u0, 1.6), 2.55, 0.32, DVec3::Y),
            (DVec3::new(semi, u0 + 0.3, 0.9), 1.3, 0.15, DVec3::Y),
        ];
        self.pair(&wing, WHITE);
        // Nacelles under the wing, the propellers ahead.
        let ex = 4.05;
        for s in [1.0, -1.0] {
            let c = DVec3::new(ex * s, u0 - 0.45, 0.6);
            let rings = [
                (-3.2, 0.25),
                (-1.5, 0.8),
                (1.0, 1.0),
                (2.4, 0.85),
                (2.9, 0.55),
            ];
            let polys: Vec<Vec<DVec3>> = rings
                .iter()
                .map(|&(f, k)| {
                    ring(
                        c + DVec3::Z * f,
                        DVec3::X * 0.55 * k,
                        DVec3::Y * 0.7 * k,
                        10,
                    )
                })
                .collect();
            self.mesh.sweep(&polys, |_| WHITE);
            self.propeller(c + DVec3::Z * 3.0, 3.93 / 2.0, 6, 0.3 * s);
        }
        // The T-tail.
        let top = self.fin((r * 0.75, -half + 8.0 * 0.2 + 4.6), 4.4, 4.6, 1.8, 36.0);
        self.pair(
            &[
                (DVec3::new(0.0, top.y, top.z + 0.3), 1.9, 0.2, DVec3::Y),
                (
                    DVec3::new(3.65, top.y + 0.1, top.z - 0.4),
                    1.1,
                    0.1,
                    DVec3::Y,
                ),
            ],
            self.tail,
        );
        self.wingtip_lights(
            DVec3::new(semi + 0.05, u0 + 0.3, 0.6),
            DVec3::new(0.0, r * 0.6, -half - 0.05),
        );
        self.beacons(0.0, u0 + 0.2, -r);
        // The gear, down: the mains in the fuselage's side pods.
        self.gear(r, half - 2.6, 0.2, r * 0.95, 0.9);
        for s in [1.0, -1.0] {
            self.light(
                DVec3::new(s * 2.0, u0, 1.65),
                LANDING,
                0.4,
                Glow::Landing,
                0.0,
            );
        }
    }

    /// Cessna 172: 8.28 m long, 11 m span, a high strut-braced wing, a
    /// two-bladed propeller 1.9 m across, fixed tricycle gear.
    fn light_aircraft(&mut self) {
        let half = 8.28 / 2.0;
        // A slimmer, boxier fuselage: (forward, up, half-width, half-height).
        let rings = [
            (-half, 0.25, 0.08, 0.12),
            (-half + 2.4, 0.05, 0.28, 0.34),
            (-0.6, -0.05, 0.52, 0.62),
            (1.6, -0.05, 0.54, 0.65),
            (2.3, -0.12, 0.5, 0.5),
            (3.9, -0.15, 0.4, 0.36),
            (half - 0.1, -0.15, 0.25, 0.25),
        ];
        let polys: Vec<Vec<DVec3>> = rings
            .iter()
            .map(|&(f, u, w, h)| ring(DVec3::new(0.0, u, f), DVec3::X * w, DVec3::Y * h, 12))
            .collect();
        self.mesh.sweep(&polys, |face| match face {
            // The windscreen and side windows.
            Face::Side(3, k) if (1..=4).contains(&k) => GLASS,
            Face::Side(2, k) if k == 1 || k == 4 => GLASS,
            Face::Side(_, k) if (7..=10).contains(&k) => BELLY,
            _ => WHITE,
        });
        self.propeller(DVec3::new(0.0, -0.15, half), 0.95, 2, 0.4);
        // The wing on the cabin's roof.
        let u0 = 0.6;
        let semi = 11.0 / 2.0;
        self.pair(
            &[
                (DVec3::new(0.0, u0, 1.5), 1.63, 0.2, DVec3::Y),
                (DVec3::new(2.5, u0 + 0.07, 1.5), 1.63, 0.2, DVec3::Y),
                (DVec3::new(semi, u0 + 0.16, 1.3), 1.15, 0.12, DVec3::Y),
            ],
            WHITE,
        );
        for s in [1.0, -1.0] {
            self.strut(
                DVec3::new(0.5 * s, -0.45, 1.0),
                DVec3::new(2.6 * s, u0, 0.9),
                0.05,
                WHITE,
            );
            // The main gear's spring legs and wheels.
            self.strut(
                DVec3::new(0.45 * s, -0.55, 0.4),
                DVec3::new(1.25 * s, -1.25, 0.3),
                0.04,
                METAL,
            );
            self.wheel(DVec3::new(1.25 * s, -1.3, 0.3), 0.25);
        }
        self.strut(
            DVec3::new(0.0, -0.35, 3.2),
            DVec3::new(0.0, -1.3, 3.25),
            0.04,
            METAL,
        );
        self.wheel(DVec3::new(0.0, -1.35, 3.25), 0.2);
        // The tail.
        self.fin((0.25, -half + 1.5), 1.45, 1.5, 0.65, 35.0);
        self.pair(
            &[
                (DVec3::new(0.0, 0.25, -half + 1.3), 1.2, 0.1, DVec3::Y),
                (DVec3::new(1.7, 0.27, -half + 1.0), 0.75, 0.06, DVec3::Y),
            ],
            WHITE,
        );
        self.wingtip_lights(
            DVec3::new(semi + 0.03, u0 + 0.16, 0.9),
            DVec3::new(0.0, 0.25, -half - 0.03),
        );
        self.beacons(-half + 0.6, 1.8, -0.3);
        self.light(
            DVec3::new(-1.6, u0, 1.52),
            LANDING,
            0.25,
            Glow::Landing,
            0.0,
        );
    }

    /// EC135: 10.2 m rotor, 12.2 m overall, a pod-and-boom fuselage on
    /// skids.
    fn helicopter(&mut self) {
        // The cabin pod: (forward, up, half-width, half-height).
        let pod = [
            (-2.6, 0.35, 0.3, 0.35),
            (-1.6, 0.15, 0.7, 0.75),
            (0.4, 0.0, 0.8, 0.85),
            (1.6, -0.1, 0.78, 0.8),
            (2.4, -0.25, 0.6, 0.6),
            (2.9, -0.4, 0.3, 0.32),
        ];
        let polys: Vec<Vec<DVec3>> = pod
            .iter()
            .map(|&(f, u, w, h)| ring(DVec3::new(0.0, u, f), DVec3::X * w, DVec3::Y * h, 12))
            .collect();
        self.mesh.sweep(&polys, |face| match face {
            Face::Side(3, k) | Face::Side(4, k) if k <= 5 || k == 11 => GLASS,
            Face::Side(2, k) if k == 0 || k == 5 => GLASS,
            Face::Side(_, k) if (7..=10).contains(&k) => self.tail,
            _ => WHITE,
        });
        // The boom, its fin and stabiliser.
        let boom = [
            ring(
                DVec3::new(0.0, 0.45, -2.0),
                DVec3::X * 0.32,
                DVec3::Y * 0.32,
                8,
            ),
            ring(
                DVec3::new(0.0, 0.55, -6.4),
                DVec3::X * 0.16,
                DVec3::Y * 0.2,
                8,
            ),
        ];
        self.mesh.sweep(&boom, |_| WHITE);
        self.fin((0.5, -5.7), 1.5, 1.1, 0.6, 30.0);
        self.pair(
            &[
                (DVec3::new(0.0, 0.5, -4.8), 0.6, 0.06, DVec3::Y),
                (DVec3::new(1.1, 0.5, -4.9), 0.45, 0.05, DVec3::Y),
            ],
            self.tail,
        );
        // The tail rotor on the left of the fin, a disc of two blades.
        let hub = DVec3::new(-0.3, 1.2, -6.5);
        for a in [0.4f64, 0.4 + std::f64::consts::FRAC_PI_2] {
            let d = DVec3::new(0.0, a.sin(), a.cos()) * 0.95;
            self.strut(hub - d, hub + d, 0.06, DARK);
        }
        // The engine fairing, mast and main rotor: four blades, 5.1 m.
        let hump = [
            ring(
                DVec3::new(0.0, 0.75, -2.0),
                DVec3::X * 0.35,
                DVec3::Y * 0.2,
                8,
            ),
            ring(
                DVec3::new(0.0, 0.9, -0.4),
                DVec3::X * 0.55,
                DVec3::Y * 0.4,
                8,
            ),
            ring(
                DVec3::new(0.0, 0.85, 0.9),
                DVec3::X * 0.4,
                DVec3::Y * 0.25,
                8,
            ),
        ];
        self.mesh.sweep(&hump, |_| WHITE);
        let top = DVec3::new(0.0, 1.75, 0.0);
        self.strut(DVec3::new(0.0, 1.1, 0.0), top, 0.1, GREY);
        let hub = [
            ring(top - DVec3::Y * 0.12, DVec3::X * 0.3, DVec3::Z * 0.3, 8),
            ring(top + DVec3::Y * 0.12, DVec3::X * 0.22, DVec3::Z * 0.22, 8),
        ];
        self.mesh.sweep(&hub, |_| GREY);
        for b in 0..4 {
            let a = 0.3 + b as f64 * std::f64::consts::FRAC_PI_2;
            let out = DVec3::new(a.sin(), 0.0, a.cos());
            let side = DVec3::new(a.cos(), 0.0, -a.sin());
            let polys: Vec<Vec<DVec3>> = [(0.05, 0.0), (1.0, 0.12)]
                .iter()
                .map(|&(k, droop)| {
                    let le = top + out * 5.1 * k + side * 0.15 - DVec3::Y * droop;
                    foil(le, -side, 0.3, DVec3::Y, 0.05)
                })
                .collect();
            self.mesh.sweep(&polys, |_| DARK);
        }
        // Skids and their cross tubes.
        for s in [1.0, -1.0] {
            let x = 1.05 * s;
            let skid = [
                ring(
                    DVec3::new(x, -1.42, -1.6),
                    DVec3::X * 0.05,
                    DVec3::Y * 0.05,
                    6,
                ),
                ring(
                    DVec3::new(x, -1.42, 1.5),
                    DVec3::X * 0.05,
                    DVec3::Y * 0.05,
                    6,
                ),
                ring(
                    DVec3::new(x, -1.25, 2.0),
                    DVec3::X * 0.05,
                    DVec3::Y * 0.05,
                    6,
                ),
            ];
            self.mesh.sweep(&skid, |_| GREY);
            for f in [-0.9, 1.0] {
                self.strut(
                    DVec3::new(0.45 * s, -0.7, f),
                    DVec3::new(x, -1.42, f),
                    0.045,
                    GREY,
                );
            }
        }
        // Lights: nav lights on the cabin's flanks, a white light at the
        // tail, beacons, a landing light under the nose.
        let flank = DVec3::new(0.82, 0.1, 0.2);
        self.light(flip(flank), RED, 0.15, Glow::Steady, 0.0);
        self.light(flank, GREEN, 0.15, Glow::Steady, 0.0);
        self.light(DVec3::new(0.0, 0.6, -6.5), LAMP, 0.15, Glow::Steady, 0.0);
        self.light(DVec3::new(0.0, 2.3, -6.1), STROBE, 0.3, Glow::Strobe, 0.0);
        self.beacons(-1.8, 1.05, -0.85);
        self.light(
            DVec3::new(0.0, -0.75, 2.3),
            LANDING,
            0.3,
            Glow::Landing,
            0.0,
        );
    }
}

/// `p` mirrored to the left.
fn flip(p: DVec3) -> DVec3 {
    DVec3::new(-p.x, p.y, p.z)
}

/// The mesh of `c` with the default tail (for tests).
pub fn mesh(c: Category) -> Vec<Vertex> {
    c.design(TAIL).mesh.0
}

/// How far the model's lowest point (its wheels or skids) is under its
/// origin, metres: an aircraft on the ground has its origin this high.
pub fn wheels_m(c: Category) -> f64 {
    static DEPTH: std::sync::OnceLock<Vec<(Category, f64)>> = std::sync::OnceLock::new();
    DEPTH
        .get_or_init(|| {
            Category::ALL
                .iter()
                .map(|c| {
                    let low = mesh(*c)
                        .iter()
                        .map(|v| v.pos.get(1).copied().unwrap_or(0.0))
                        .fold(0.0f32, f32::min);
                    (*c, -f64::from(low))
                })
                .collect()
        })
        .iter()
        .find(|x| x.0 == c)
        .map_or(0.0, |x| x.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::model::volume;

    fn extent(v: &[Vertex], axis: usize) -> f32 {
        let at = |v: &Vertex| v.pos.get(axis).copied().unwrap_or(0.0);
        v.iter().map(at).fold(f32::MIN, f32::max) - v.iter().map(at).fold(f32::MAX, f32::min)
    }

    /// Every category is a set of closed solids wound outward (the faces'
    /// area vectors cancel, the volume is positive), at its real size.
    #[test]
    fn every_aircraft_is_whole_and_life_sized() {
        // Length and span bands (m), from the real types.
        let bands = [
            (NarrowBody, 33.0..45.0, 33.0..38.0),
            (WideBody, 63.0..77.0, 60.0..68.0),
            (RegionalJet, 30.0..39.0, 23.0..27.0),
            (Turboprop, 25.0..33.0, 26.0..29.0),
            (BusinessJet, 18.0..24.0, 19.0..22.0),
            (Helicopter, 10.0..14.0, 9.5..11.0),
            (Light, 7.5..9.0, 10.5..11.5),
        ];
        for (c, len, span) in bands {
            let v = mesh(c);
            assert!(v.len() > 300 && v.len().is_multiple_of(3), "{c:?}");
            let (mut sum, mut area) = (DVec3::ZERO, 0.0);
            for [a, b, d] in v.as_chunks::<3>().0 {
                let p = |v: &Vertex| glam::Vec3::from_array(v.pos).as_dvec3();
                let n = (p(b) - p(a)).cross(p(d) - p(a));
                sum += n;
                area += n.length();
            }
            assert!(sum.length() < area * 1e-4, "{c:?} is open: {sum} of {area}");
            assert!(volume(&v) > 0.0, "{c:?} is inside out");
            let (l, s) = (f64::from(extent(&v, 2)), f64::from(extent(&v, 0)));
            assert!(len.contains(&l), "{c:?} is {l} m long");
            assert!(span.contains(&s), "{c:?} spans {s} m");
        }
        assert!(extent(&mesh(WideBody), 2) > extent(&mesh(NarrowBody), 2) * 1.6);
        // Each stands on its gear, as high as the real ones (m from the
        // fuselage's axis to the ground).
        for (c, h) in [
            (NarrowBody, 3.0..4.5),
            (WideBody, 4.5..7.0),
            (RegionalJet, 2.0..3.2),
            (BusinessJet, 1.6..2.6),
            (Turboprop, 1.8..2.8),
            (Light, 1.2..1.9),
        ] {
            assert!(h.contains(&wheels_m(c)), "{c:?} stands {} m", wheels_m(c));
        }
    }

    /// Red on the left wingtip, green on the right, white at the tail, at
    /// the ends of the aircraft; beacons on the centreline.
    #[test]
    fn lights_are_at_the_wingtips_and_tail() {
        for c in Category::ALL {
            let d = c.design(TAIL);
            let v = &d.mesh.0;
            let half_span = f64::from(extent(v, 0)) / 2.0;
            let min_z = v
                .iter()
                .map(|v| f64::from(v.pos[2]))
                .fold(f64::MAX, f64::min);
            let find = |colour| d.lights.iter().find(|l| l.colour == colour);
            let (red, green, tail) = (find(RED), find(GREEN), find(LAMP));
            assert!(red.is_some() && green.is_some() && tail.is_some(), "{c:?}");
            let (Some(red), Some(green), Some(tail)) = (red, green, tail) else {
                continue;
            };
            assert!(
                red.pos.x < 0.0 && green.pos.x > 0.0 && red.pos.x == -green.pos.x,
                "{c:?}"
            );
            if c != Helicopter {
                assert!(
                    green.pos.x > half_span * 0.9,
                    "{c:?}: {} of {half_span}",
                    green.pos.x
                );
            }
            assert!(tail.pos.z < min_z + 1.0 && tail.pos.x == 0.0, "{c:?}");
            assert!(d.lights.iter().any(|l| l.glow == Glow::Strobe));
            assert!(d.lights.iter().any(|l| l.glow == Glow::Landing));
            assert!(
                d.lights
                    .iter()
                    .filter(|l| l.glow == Glow::Beacon)
                    .all(|l| l.pos.x == 0.0),
                "{c:?}"
            );
        }
    }

    #[test]
    fn types_map_to_categories() {
        let cases = [
            ("A20N", Some(NarrowBody)),
            ("a321", Some(NarrowBody)),
            ("B738", Some(NarrowBody)),
            ("B38M", Some(NarrowBody)),
            ("B752", Some(NarrowBody)),
            ("BCS3", Some(NarrowBody)),
            ("B77W", Some(WideBody)),
            ("B789", Some(WideBody)),
            ("A359", Some(WideBody)),
            ("A388", Some(WideBody)),
            ("A332", Some(WideBody)),
            ("B744", Some(WideBody)),
            ("CRJ9", Some(RegionalJet)),
            ("E175", Some(RegionalJet)),
            ("E75L", Some(RegionalJet)),
            ("E190", Some(RegionalJet)),
            ("AT76", Some(Turboprop)),
            ("DH8D", Some(Turboprop)),
            ("BE20", Some(Turboprop)),
            ("C172", Some(Light)),
            ("PC12", Some(Light)),
            ("SR22", Some(Light)),
            ("P28A", Some(Light)),
            ("BE36", Some(Light)),
            ("C130", Some(Turboprop)),
            ("GLF6", Some(BusinessJet)),
            ("CL35", Some(BusinessJet)),
            ("C68A", Some(BusinessJet)),
            ("E55P", Some(BusinessJet)),
            ("LJ45", Some(BusinessJet)),
            ("R44", Some(Helicopter)),
            ("EC35", Some(Helicopter)),
            ("H60", Some(Helicopter)),
            ("A139", Some(Helicopter)),
            ("B407", Some(Helicopter)),
            (" s76 ", Some(Helicopter)),
            ("ZZZZ", None),
            ("", None),
            ("GLID", None),
        ];
        for (t, c) in cases {
            assert_eq!(Category::from_icao_type(t), c, "{t}");
        }
        assert_eq!(Category::from_adsb_category("A1"), Some(Light));
        assert_eq!(Category::from_adsb_category("A3"), Some(NarrowBody));
        assert_eq!(Category::from_adsb_category("A5"), Some(WideBody));
        assert_eq!(Category::from_adsb_category("A7"), Some(Helicopter));
        assert_eq!(Category::from_adsb_category("A0"), None);
        assert_eq!(Category::from_adsb_category("A6"), None);
        assert_eq!(Category::from_adsb_category("B1"), None);
    }
}
