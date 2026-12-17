//! Biology: chemistry's kernels at work in cells, bodies and populations.

pub mod axon;
pub mod hormone;
pub mod lung;
pub mod selection;

pub mod balanced_selection;
pub mod breath;
pub mod breath_ph;
pub mod cell_division;
pub mod cell_in_a_bath;
pub mod copying_cycles;
pub mod countercurrent;
pub mod drift;
pub mod enzyme_warmth;
pub mod filtration;
pub mod folding;
pub mod haemoglobin;
pub mod hunters_and_hunted;
pub mod insulin;
pub mod linkage;
pub mod muscle;
pub mod noncompetitive;
pub mod one_gene_cross;
pub mod quantal_release;
pub mod refractory;
pub mod surface_volume;
pub mod synapses;
pub mod three_forms;
pub mod x_linked;

pub mod action_potential;
pub mod amino_acid;
pub mod bacteria;
pub mod cell_cycle;
pub mod cell_size;
pub mod circulation;
pub mod dihybrid;
pub mod dose_response;
pub mod drug_clearance;
pub mod endocrine_axis;
pub mod enzyme;
pub mod feedback_inhibition;
pub mod focusing;
pub mod gene_expression;
pub mod hardy_weinberg;
pub mod hill_plot;
pub mod inhibition;
pub mod kidney;
pub mod lac_operon;
pub mod lineweaver_burk;
pub mod membrane_potential;
pub mod receptor;

use crate::Lens;

pub static LENSES: &[Lens] = &[
    enzyme::ENZYME,
    inhibition::INHIBITION,
    drug_clearance::CLEARANCE,
    noncompetitive::NONCOMPETITIVE,
    dose_response::DOSE_RESPONSE,
    hormone::HORMONE,
    membrane_potential::MEMBRANE,
    action_potential::SPIKE,
    axon::AXON,
    refractory::REFRACTORY,
    muscle::MUSCLE,
    quantal_release::QUANTAL,
    hardy_weinberg::DRIFT,
    drift::FIXATION,
    selection::SELECTION,
    balanced_selection::BALANCED,
    haemoglobin::HAEMOGLOBIN,
    synapses::SYNAPSES,
    cell_in_a_bath::CELL,
    cell_size::REACH,
    surface_volume::SURFACE_VOLUME,
    one_gene_cross::MONOHYBRID,
    dihybrid::DIHYBRID,
    linkage::LINKAGE,
    cell_division::DIVISION,
    copying_cycles::CYCLES_LENS,
    x_linked::SEX_LINKED,
    three_forms::BLOOD_TYPES,
    receptor::RECEPTOR,
    breath_ph::BREATH_PH,
    insulin::INSULIN,
    amino_acid::AMINO,
    focusing::FOCUS,
    folding::FOLDING,
    enzyme_warmth::ENZYME_WARMTH,
    kidney::KIDNEY,
    filtration::FILTRATION,
    circulation::CIRCULATION,
    lung::LUNG,
    breath::BREATH,
    countercurrent::COUNTERCURRENT,
    bacteria::PLATE,
    hunters_and_hunted::CHASE,
    lineweaver_burk::LINEWEAVER_BURK,
    feedback_inhibition::FEEDBACK_INHIBITION,
    gene_expression::GENE_EXPRESSION,
    lac_operon::LAC_OPERON,
    hill_plot::HILL_PLOT,
    endocrine_axis::ENDOCRINE_AXIS,
    cell_cycle::CELL_CYCLE,
];

#[cfg(test)]
mod tests {
    /// Each run of time the pass changed does at most a frame's work, counted in its own time:
    /// asked for 2.7 frames' most (100,000 steps each; not a whole number of them, so a run that
    /// repeats does not come round to where it was) it runs what it runs asked for two (the
    /// most, both), asked for the largest time the same; a time that is not finite or less than
    /// none is no step of time, so none can ask it. Counted in model time, never timed, so no
    /// load on the machine decides it.
    #[test]
    fn an_advance_of_any_time_returns() {
        type Run = (&'static str, fn() -> f64, fn(f64) -> Vec<u64>);
        let runs: [Run; 12] = [
            (
                "bacteria",
                || 0.01,
                |t| {
                    let mut m = super::bacteria::Plate::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "breath",
                || 0.002,
                |t| {
                    let mut m = super::breath::Breath::new();
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "circulation",
                || 0.002,
                |t| {
                    let mut m = super::circulation::Circulation::new();
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "drug clearance",
                || 0.05,
                |t| {
                    let mut m = super::drug_clearance::Clearance::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "folding",
                || 0.05,
                |t| {
                    let mut m = super::folding::Folding::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "hormone",
                || 0.05,
                |t| {
                    let mut m = super::hormone::Hormone::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "hunters",
                || 0.01,
                |t| {
                    let mut m = super::hunters_and_hunted::Chase::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "lung",
                || 0.001 * 6. / super::lung::Lung::new(1).transit,
                |t| {
                    let mut m = super::lung::Lung::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "membrane",
                || crate::chem::nernst::TICK,
                |t| {
                    let mut m = super::membrane_potential::Membrane::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "muscle",
                || 0.05,
                |t| {
                    let mut m = super::muscle::Muscle::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "receptor",
                || super::receptor::WINDOW,
                |t| {
                    let mut m = super::receptor::Receptor::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "refractory",
                || 0.05,
                |t| {
                    let mut m = super::refractory::Refractory::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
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
