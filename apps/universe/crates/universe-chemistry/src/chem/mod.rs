//! Chemistry: matter's kernels, counted as molecules that meet and change.

pub mod bench;
pub mod bond_vibration;
pub mod box3d;
pub mod catalyst;
pub mod chromatography;
pub mod copying;
pub mod distillation;
pub mod electrolysis;
pub mod extraction;
pub mod gel;
pub mod mol3d;
pub mod orbital;
pub mod orbitals;
pub mod plating;
pub mod real_gas;
pub mod shared_electron;
pub mod solution3d;
pub mod spine;
pub mod titration;
pub mod vapour;
pub mod warmth_shift;
pub mod water_ionization;

pub mod arrhenius;
pub mod beer_lambert;
pub mod buffer;
pub mod concentration_cell;
pub mod effusion;
pub mod equilibrium;
pub mod first_order;
pub mod free_energy;
pub mod galvanic_cell;
pub mod henry;
pub mod hydrogen;
pub mod limiting_reagent;
pub mod mass_spec;
pub mod nernst;
pub mod osmosis;
pub mod partial_pressures;
pub mod second_order;
pub mod solubility;
pub mod weak_acid;
pub mod weak_titration;

pub mod boiling_elevation;
pub mod calorimetry;
pub mod electron_geometry;
pub mod freezing_depression;

pub mod ir_band;
pub mod le_chatelier;
pub mod sn1;
pub mod sn2;

pub mod bond_enthalpy;
pub mod chirality;
pub mod hess;
pub mod hund;
pub mod hybridisation;
pub mod intermolecular_forces;
pub mod molecular_orbitals;
pub mod molecular_polarity;
pub mod nmr_multiplet;
pub mod periodic_trends;
pub mod uv_vis;

pub mod entropy_of_mixing;
pub mod moles;
pub mod redox;

use crate::Lens;

pub static LENSES: &[Lens] = &[
    arrhenius::ARRHENIUS,
    first_order::FIRST_ORDER,
    second_order::SECOND_ORDER,
    equilibrium::EQUILIBRIUM,
    free_energy::DIRECTION,
    warmth_shift::VANT_HOFF,
    catalyst::CATALYST,
    galvanic_cell::CELL,
    concentration_cell::CONCENTRATION_CELL,
    plating::PLATING,
    electrolysis::ELECTROLYSIS,
    buffer::BUFFER,
    titration::TITRATION,
    water_ionization::WATER_IONIZATION,
    solubility::SALT,
    beer_lambert::BEER_LAMBERT,
    osmosis::OSMOSIS,
    effusion::EFFUSION,
    vapour::RAOULT,
    gel::GEL,
    chromatography::CHROMATOGRAPHY,
    distillation::DISTILLATION,
    extraction::LENS,
    nernst::NERNST,
    hydrogen::HYDROGEN,
    orbital::ORBITAL,
    orbitals::ORBITALS,
    shared_electron::SHARED_ELECTRON,
    bond_vibration::BOND,
    copying::COPYING,
    weak_acid::LENS,
    weak_titration::LENS,
    limiting_reagent::LENS,
    calorimetry::LENS,
    boiling_elevation::LENS,
    freezing_depression::LENS,
    electron_geometry::LENS,
    sn1::LENS,
    sn2::LENS,
    le_chatelier::LE_CHATELIER,
    ir_band::LENS,
    hess::LENS,
    molecular_polarity::LENS,
    nmr_multiplet::LENS,
    uv_vis::LENS,
    intermolecular_forces::LENS,
    bond_enthalpy::LENS,
    chirality::LENS,
    partial_pressures::LENS,
    henry::LENS,
    mass_spec::LENS,
    real_gas::LENS,
    molecular_orbitals::LENS,
    hybridisation::LENS,
    periodic_trends::LENS,
    hund::LENS,
    moles::LENS,
    entropy_of_mixing::LENS,
    redox::LENS,
];

#[cfg(test)]
mod runs {
    /// Each run of time the pass changed does at most a frame's work, counted in its own time:
    /// asked for 2.7 frames' most (100,000 steps each; not a whole number of them, so a run that
    /// repeats does not come round to where it was) it runs what it runs asked for two (the
    /// most, both), asked for the largest time the same; a time that is not finite or less than
    /// none is no step of time, so none can ask it. Counted in model time, never timed, so no
    /// load on the machine decides it.
    #[test]
    fn an_advance_of_any_time_returns() {
        type Run = (&'static str, fn() -> f64, fn(f64) -> Vec<u64>);
        let runs: [Run; 5] = [
            (
                "bond vibration",
                || super::bond_vibration::BondVibration::new().one.s.h.s(),
                |t| {
                    let mut m = super::bond_vibration::BondVibration::new();
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "le chatelier",
                || 0.01,
                |t| {
                    let mut m = super::le_chatelier::LeChatelier::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "nernst",
                || super::nernst::TICK,
                |t| {
                    let mut m = super::nernst::Nernst::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "solubility",
                || 0.02,
                |t| {
                    let mut m = super::solubility::Salt::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "vapour",
                || 0.05,
                |t| {
                    let mut m = super::vapour::Raoult::new(1);
                    m.advance(crate::units::Q::new(t));
                    crate::kit::shown_bits(&m)
                },
            ),
        ];
        std::thread::scope(|s| {
            for (name, step, run) in runs {
                s.spawn(move || {
                    let most = run(200_000. * step());
                    assert_eq!(
                        run(271_828. * step()),
                        most,
                        "{name}: ran past a frame's most"
                    );
                    assert_eq!(run(crate::Dt::MOST.s()), most, "{name}: the largest time");
                    for t in [f64::INFINITY, f64::NAN, -1.] {
                        assert_eq!(crate::Dt::new(t), None, "{name}: {t}");
                    }
                });
            }
        });
    }
}
