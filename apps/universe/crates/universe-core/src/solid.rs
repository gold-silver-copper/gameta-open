//! A model's picture in three dimensions: which scene draws it, and the state the scene's
//! shader reads. The model stays the science; [`crate::Model::solid`] writes what it holds
//! now into [`Solid::data`], and the scene's WGSL (in [`SCENES`]) draws only that.

use crate::{Rgb, Stage};

/// The scenes drawn in three dimensions, each one WGSL file defining
/// `map_<name>(p) -> vec2<f32>` (distance, material) and `vol_<name>(ro, rd, tmax) -> vec4<f32>`
/// (glow along the ray, premultiplied, and opacity). Its index here is [`Solid::scene`].
pub const SCENES: &[(&str, &str)] = &[
    ("enzymes", include_str!("solid/enzymes.wgsl")),
    ("orbital", include_str!("solid/orbital.wgsl")),
    ("membrane", include_str!("solid/membrane.wgsl")),
    ("haemoglobin", include_str!("solid/haemoglobin.wgsl")),
    ("chains", include_str!("solid/chains.wgsl")),
    ("blood_cell", include_str!("solid/blood_cell.wgsl")),
    ("axon", include_str!("solid/axon.wgsl")),
    ("sarcomere", include_str!("solid/sarcomere.wgsl")),
    ("heart", include_str!("solid/heart.wgsl")),
    ("meadow", include_str!("solid/meadow.wgsl")),
    ("bark", include_str!("solid/bark.wgsl")),
    ("molecule", include_str!("solid/molecule.wgsl")),
    ("gas", include_str!("solid/gas.wgsl")),
    ("nuclei", include_str!("solid/nuclei.wgsl")),
    ("town", include_str!("solid/town.wgsl")),
    ("peas", include_str!("solid/peas.wgsl")),
    ("garden", include_str!("solid/garden.wgsl")),
    ("amino", include_str!("solid/amino.wgsl")),
    ("alveolus", include_str!("solid/alveolus.wgsl")),
    ("corpuscle", include_str!("solid/corpuscle.wgsl")),
    ("exchange", include_str!("solid/exchange.wgsl")),
    ("culture", include_str!("solid/culture.wgsl")),
    ("neuron", include_str!("solid/neuron.wgsl")),
    ("expression", include_str!("solid/expression.wgsl")),
    ("plate", include_str!("solid/plate.wgsl")),
    ("receptor", include_str!("solid/receptor.wgsl")),
    ("glands", include_str!("solid/glands.wgsl")),
    ("chembox", include_str!("solid/chembox.wgsl")),
    ("helix", include_str!("solid/helix.wgsl")),
    ("spreading", include_str!("solid/spreading.wgsl")),
    ("coins", include_str!("solid/coins.wgsl")),
    ("galton", include_str!("solid/galton.wgsl")),
    ("synapse", include_str!("solid/synapse.wgsl")),
    ("binding", include_str!("solid/binding.wgsl")),
    ("chromosomes", include_str!("solid/chromosomes.wgsl")),
    ("family", include_str!("solid/family.wgsl")),
    ("polariser", include_str!("solid/polariser.wgsl")),
    ("tubule", include_str!("solid/tubule.wgsl")),
    ("pathway", include_str!("solid/pathway.wgsl")),
    ("chest", include_str!("solid/chest.wgsl")),
    ("pcr", include_str!("solid/pcr.wgsl")),
    ("islet", include_str!("solid/islet.wgsl")),
    ("samples", include_str!("solid/samples.wgsl")),
    ("bloodgas", include_str!("solid/bloodgas.wgsl")),
    ("flatcell", include_str!("solid/flatcell.wgsl")),
    ("roundcell", include_str!("solid/roundcell.wgsl")),
    ("gel", include_str!("solid/gel.wgsl")),
    ("plate_dish", include_str!("solid/plate_dish.wgsl")),
    ("crystal", include_str!("solid/crystal.wgsl")),
    ("pipe", include_str!("solid/pipe.wgsl")),
    ("magnet", include_str!("solid/magnet.wgsl")),
    ("coil", include_str!("solid/coil.wgsl")),
    ("tank", include_str!("solid/tank.wgsl")),
    ("ramp", include_str!("solid/ramp.wgsl")),
    ("pendulum", include_str!("solid/pendulum.wgsl")),
    ("pulley", include_str!("solid/pulley.wgsl")),
    ("solution", include_str!("solid/solution.wgsl")),
    ("carts", include_str!("solid/carts.wgsl")),
    ("coaster", include_str!("solid/coaster.wgsl")),
    ("rutherford", include_str!("solid/rutherford.wgsl")),
    ("doppler", include_str!("solid/doppler.wgsl")),
    ("photo", include_str!("solid/photo.wgsl")),
    ("fall", include_str!("solid/fall.wgsl")),
    ("settle", include_str!("solid/settle.wgsl")),
    ("venturi", include_str!("solid/venturi.wgsl")),
    ("plates", include_str!("solid/plates.wgsl")),
    ("cooling", include_str!("solid/cooling.wgsl")),
    ("organ", include_str!("solid/organ.wgsl")),
    ("hpa", include_str!("solid/hpa.wgsl")),
    ("retina", include_str!("solid/retina.wgsl")),
    ("chambers", include_str!("solid/chambers.wgsl")),
    ("resonance", include_str!("solid/resonance.wgsl")),
    ("film", include_str!("solid/film.wgsl")),
    ("tissue", include_str!("solid/tissue.wgsl")),
    ("fibre", include_str!("solid/fibre.wgsl")),
    ("wavebox", include_str!("solid/wavebox.wgsl")),
    ("dating", include_str!("solid/dating.wgsl")),
    ("vial", include_str!("solid/vial.wgsl")),
    ("hydrogen", include_str!("solid/hydrogen.wgsl")),
];

/// The inks the scenes' shading reads, as WGSL constants `INK_<NAME>` (sRGB; `lin` them): the
/// same inks the flat pictures use, so a potassium ion or a lipid is one colour in 2D and 3D.
pub fn palette() -> String {
    use crate::ink;
    let inks: &[(&str, crate::Rgb)] = &[
        ("WARM", ink::WARM),
        ("COOL", ink::COOL),
        ("GOLD", ink::GOLD),
        ("GREEN", ink::GREEN),
        ("VIOLET", ink::VIOLET),
        ("HOT", ink::HOT),
        ("PINK", ink::PINK),
        ("INK", ink::INK),
        ("MUTED", ink::MUTED),
        ("POTASSIUM", ink::POTASSIUM),
        ("SODIUM", ink::SODIUM),
        ("SUBSTRATE", ink::SUBSTRATE),
        ("INHIBITOR", ink::INHIBITOR),
        ("MEMBRANE_PROTEIN", ink::MEMBRANE_PROTEIN),
        ("LIPID", ink::LIPID),
        ("NEGATIVE", ink::NEGATIVE),
        ("POSITIVE", ink::POSITIVE),
    ];
    inks.iter()
        .map(|(n, [r, g, b])| {
            format!("const INK_{n}: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?});\n")
        })
        .collect()
}

/// The index of the scene called `name` in [`SCENES`].
pub fn scene(name: &str) -> u32 {
    SCENES.iter().position(|(n, _)| *n == name).unwrap_or(0) as u32
}

/// Where the camera looks from at first: round `at`, `distance` away, turned `yaw` about
/// the upright and raised `pitch` (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub at: [f32; 3],
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
}

/// A label at a point of the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub at: [f32; 3],
    pub text: String,
    pub color: Rgb,
}

/// What a model looks like now, in three dimensions.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    /// Index into [`SCENES`].
    pub scene: u32,
    /// The state the shader reads with `D(i)`, laid out by the model.
    pub data: Vec<f32>,
    /// Labels on points of the scene.
    pub labels: Vec<Label>,
    /// Labels on the picture's own stage (1.6 by 1, Y down), where the 2D picture puts them.
    pub flat: Stage,
    /// Where each part is at work, in the order of [`crate::Model::parts`].
    pub spots: Vec<Option<[f32; 3]>>,
    pub view: View,
}

/// The place among `n` of the `k`th of them, spread out (a stride near the golden share of
/// `n`, with no factor in common with it): so the first few are not all in one corner.
pub fn scattered(k: usize, n: usize) -> usize {
    fn gcd(a: usize, b: usize) -> usize {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let n = n.max(1);
    // Products widened so neither overflows; each result is below `n`.
    let golden = usize::try_from(n as u128 * 618 / 1000).unwrap_or(1);
    let stride = (golden..n).find(|s| *s > 1 && gcd(*s, n) == 1).unwrap_or(1);
    usize::try_from(k as u128 * stride as u128 % n as u128).unwrap_or(0)
}

impl Solid {
    /// A key: lines of coloured text stacked down the picture's top left corner, a name and its
    /// ink each.
    pub fn key(&mut self, items: &[(String, crate::Rgb)]) {
        for (i, (text, color)) in items.iter().enumerate() {
            let at = [0.06, 0.07 + 0.075 * i as f32];
            self.flat
                .tag(at, text.clone(), *color, crate::Anchor::Start);
        }
    }
    /// The `n` slots from `first` filled in their scattered order ([`scattered`]): the first
    /// `count` of each run `(value, count)` in turn, the rest 0. Slots past the last index,
    /// or more than an allocation can hold, are refused whole: none is written.
    pub fn put_scattered(&mut self, first: usize, n: usize, runs: &[(f32, usize)]) {
        let Some(end) = first.checked_add(n).filter(|_| n > 0) else {
            return;
        };
        if self
            .data
            .try_reserve(end.saturating_sub(self.data.len()))
            .is_err()
        {
            return;
        }
        self.data.resize(end.max(self.data.len()), 0.);
        let mut values = runs.iter().flat_map(|&(v, c)| std::iter::repeat_n(v, c));
        for k in 0..n {
            if let Some(slot) = self.data.get_mut(first + scattered(k, n)) {
                *slot = values.next().unwrap_or(0.);
            }
        }
    }
    pub fn new(scene: &str, view: View) -> Self {
        Self {
            scene: self::scene(scene),
            data: Vec::new(),
            labels: Vec::new(),
            flat: Stage::default(),
            spots: Vec::new(),
            view,
        }
    }
    /// Put `v` at `D(i)`, growing the data as needed (the last index has no room after it,
    /// and a slot no allocation can hold is refused).
    pub fn put(&mut self, i: usize, v: f32) {
        let Some(len) = i.checked_add(1) else {
            return;
        };
        if self
            .data
            .try_reserve(len.saturating_sub(self.data.len()))
            .is_err()
        {
            return;
        }
        self.data.resize(len.max(self.data.len()), 0.);
        if let Some(slot) = self.data.get_mut(i) {
            *slot = v;
        }
    }
    pub fn label(&mut self, at: [f32; 3], text: impl Into<String>, color: Rgb) {
        self.labels.push(Label {
            at,
            text: text.into(),
            color,
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::ink;

    /// The place of the `k`th of `n` is `k` strides on, round `n`, at every size: no
    /// overflow at the largest, and every place once among a few.
    #[test]
    fn a_scattered_place_is_found_at_every_size() {
        use super::scattered;
        let n = usize::MAX;
        assert_eq!(scattered(0, n), 0);
        let one = scattered(1, n);
        let k = n - 1;
        let want = (k as u128 * one as u128 % n as u128) as usize;
        assert_eq!(scattered(k, n), want);
        let mut seen: Vec<usize> = (0..10).map(|k| scattered(k, 10)).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..10).collect::<Vec<_>>());
    }

    /// Slots past the last index are refused, not wrapped or overflowed: a scattered range
    /// that runs past it writes nothing, and the last index alone is no slot.
    #[test]
    fn slots_past_the_last_index_are_refused() {
        let mut s = super::Solid::new(
            "",
            super::View {
                at: [0.; 3],
                distance: 1.,
                yaw: 0.,
                pitch: 0.,
            },
        );
        s.put_scattered(usize::MAX, 2, &[(1., 2)]);
        s.put(usize::MAX, 1.);
        assert!(s.data.is_empty());
        s.put_scattered(1, 2, &[(1., 2)]);
        assert_eq!(s.data, [0., 1., 1.]);
    }

    /// Slots no allocation can hold are refused whole, never asked of the allocator: a
    /// scattered range ending near the last index, or a slot there, writes nothing.
    #[test]
    fn slots_no_allocation_can_hold_are_refused() {
        let mut s = super::Solid::new(
            "",
            super::View {
                at: [0.; 3],
                distance: 1.,
                yaw: 0.,
                pitch: 0.,
            },
        );
        s.put_scattered(usize::MAX - 1, 1, &[]);
        s.put(usize::MAX - 1, 1.);
        s.put(isize::MAX as usize, 1.);
        assert!(s.data.is_empty());
    }

    #[test]
    fn the_palette_is_the_flat_pictures_inks() {
        let p = super::palette();
        let [r, g, b] = ink::POTASSIUM;
        assert!(p.contains(&format!(
            "INK_POTASSIUM: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?})"
        )));
        assert_eq!(p.lines().count(), p.matches("const INK_").count());
    }
}
