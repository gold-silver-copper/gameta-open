//! Measured properties of the elements, as pinned sources print them; a test reads each back.
//! The standard electrode potentials come from Chemistry 2e's appendix "Standard Electrode
//! (Half-Cell) Potentials" (`openstax:chemistry-2e:m68870`); the first ionization energies of
//! the neutral atoms from NIST's Atomic Spectra Database (`nist:asd-ie-h-ca`, spectra H I to
//! Ca I). Names and numbers only.

use crate::units::{ElectronVolt, Q, Volt};

/// A metal's half-reaction Mⁿ⁺ + n e⁻ ⟶ M and its standard potential: (symbol, n, E° as printed).
pub const ELECTRODES: &[(&str, u32, &str)] = &[
    ("Ag", 1, "+0.7996"),
    ("Al", 3, "−1.662"),
    ("Au", 3, "+1.498"),
    ("Cu", 2, "+0.337"),
    ("Fe", 2, "−0.447"),
    ("Mg", 2, "−2.372"),
    ("Ni", 2, "−0.257"),
    ("Pb", 2, "−0.1262"),
    ("Sn", 2, "−0.1375"),
    ("Zn", 2, "−0.7618"),
];

/// The standard potential of the metal `symbol`'s half-reaction, and the electrons it takes.
pub fn standard_potential(symbol: &str) -> Option<(Q<Volt>, u32)> {
    let (_, n, e) = ELECTRODES.iter().find(|(s, ..)| *s == symbol)?;
    let v: f64 = e.replace('−', "-").parse().unwrap_or(f64::NAN);
    Some((Q::new(v), *n))
}

/// The first ionization energies of the neutral atoms hydrogen to calcium, in eV: (Z, as
/// NIST's Atomic Spectra Database prints it).
pub const FIRST_IONIZATION: &[(u32, &str)] = &[
    (1, "13.598434599702"),
    (2, "24.587389011"),
    (3, "5.391714996"),
    (4, "9.322699"),
    (5, "8.298019"),
    (6, "11.2602880"),
    (7, "14.53413"),
    (8, "13.618055"),
    (9, "17.42282"),
    (10, "21.564541"),
    (11, "5.13907696"),
    (12, "7.646236"),
    (13, "5.985769"),
    (14, "8.15168"),
    (15, "10.486686"),
    (16, "10.3600167"),
    (17, "12.967633"),
    (18, "15.7596119"),
    (19, "4.34066373"),
    (20, "6.1131549210"),
];

/// The measured energy to take the first electron from an atom of element `z` (1 to 20).
pub fn first_ionization(z: u32) -> Option<Q<ElectronVolt>> {
    let (_, printed) = FIRST_IONIZATION.iter().find(|r| r.0 == z)?;
    printed.parse().ok().map(Q::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(file: &str) -> String {
        let path = format!("{}/../../corpus/{file}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    /// A table cell's text without its markup or spaces.
    fn plain(cell: &str) -> String {
        let mut out = String::new();
        let mut tag = false;
        for c in cell.chars() {
            match c {
                '<' => tag = true,
                '>' => tag = false,
                c if !tag && !c.is_whitespace() => out.push(c),
                _ => {}
            }
        }
        out
    }

    #[test]
    fn every_standard_potential_is_its_appendix_row() {
        let text = read("openstax/chemistry-2e/m68870.cnxml");
        let rows: Vec<Vec<String>> = text
            .split("<row")
            .skip(1)
            .map(|r| {
                let r = r.split("</row>").next().unwrap_or_default();
                r.split("<entry").skip(1).map(plain).collect()
            })
            .collect();
        for (s, n, e) in ELECTRODES {
            let ions = if *n == 1 {
                String::new()
            } else {
                n.to_string()
            };
            let reaction = format!("{s}{ions}++{ions}e−⟶{s}");
            let row = rows
                .iter()
                .find(|r| r.first().is_some_and(|c| c.ends_with(&reaction)));
            let row = row.unwrap_or_else(|| panic!("{reaction}: no row"));
            assert!(
                row.get(1).is_some_and(|c| c.ends_with(e)),
                "{reaction}: {row:?}"
            );
        }
        // The Daniell cell: copper's over zinc's, 1.0988 V.
        let (cu, zn) = (standard_potential("Cu"), standard_potential("Zn"));
        let cell = cu.zip(zn).map(|((c, _), (z, _))| (c - z).value());
        assert!(cell.is_some_and(|v| (v - 1.0988).abs() < 1e-9), "{cell:?}");
    }

    #[test]
    fn every_first_ionization_is_the_neutral_atoms_in_nists_table() {
        let text = read("nist/asd-ie-h-ca.html");
        for (z, printed) in FIRST_IONIZATION {
            // Its row: the atomic number, the spectrum of the neutral atom (" I"), charge 0.
            let row = text
                .lines()
                .find(|l| {
                    l.split('|')
                        .next()
                        .is_some_and(|c| c.trim() == z.to_string())
                })
                .unwrap_or_else(|| panic!("{z}: no row"));
            let cells: Vec<&str> = row.split('|').map(str::trim).collect();
            assert!(
                cells.get(1).is_some_and(|c| c.ends_with(" I")) && cells.get(2) == Some(&"0"),
                "{z}: {row}"
            );
            // Without its markup; a value in brackets is one NIST derived, not measured alone.
            let energy = cells.get(4).map(|c| plain(c));
            let energy = energy.as_deref().map(|c| c.trim_matches(['(', ')']));
            assert_eq!(energy, Some(*printed), "{z}: {row}");
        }
        // Each period rises to its noble gas: fluorine above oxygen, chlorine above sulfur
        // (the atoms', not the molecules' F₂ and Cl₂).
        let ie = |z| first_ionization(z).map_or(f64::NAN, |q| q.value());
        assert!(
            ie(9) > ie(8) && ie(17) > ie(16),
            "{} {} {} {}",
            ie(8),
            ie(9),
            ie(16),
            ie(17)
        );
        // The noble gases the highest of their periods, the alkali metals the lowest.
        for (alkali, noble) in [(3, 10), (11, 18)] {
            let period: Vec<f64> = (alkali..=noble).map(ie).collect();
            let low = period.iter().copied().fold(f64::INFINITY, f64::min);
            let high = period.iter().copied().fold(0., f64::max);
            assert!(ie(alkali) == low && ie(noble) == high, "{period:?}");
        }
    }
}
