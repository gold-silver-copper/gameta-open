//! Genre-blind role-driven listening and critique.
//!
//! A piece can be heard by the engine as well as made by it: [`listen`]
//! lowers and renders any [`Score`], measures acoustic observables keyed
//! strictly by [`Role`] (`Open`, `Quiet`, `Lift`, `Gap`, `Hard`, `Close`),
//! [`Critique::of`] diagnoses typed faults against numeric bounds.

use crate::pattern::draw::Group;
use crate::pattern::measure::{frame, render};
use crate::pattern::score::{Chart, Role, Score};
use crate::pattern::time::{Refused, Span};
use dsp::Biquad;
use dsp::Part as _;
use dsp::measure::{amp_db, loudness, rms, true_peak};
use std::time::Instant;

/// Loudness threshold (LUFS) below which a `Hard` section is considered silent.
const SILENT_HARD_LUFS: f32 = -50.0;

/// Canonical display/aggregation order for section roles.
const ROLE_ORDER: [Role; 6] = [
    Role::Open,
    Role::Quiet,
    Role::Lift,
    Role::Gap,
    Role::Hard,
    Role::Close,
];

/// Acoustic measurements over one contiguous audio span or role aggregate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpanHearing {
    /// Integrated loudness (ITU-R BS.1770 LUFS).
    pub lufs: f32,
    /// Oversampled true peak (dBTP).
    pub true_peak_dbtp: f32,
    /// Crest factor (true peak dBTP minus RMS dB).
    pub crest_db: f32,
    /// Energy share below 120 Hz (0..1; 0 on silence).
    pub low_share: f32,
    /// Energy share between 120 Hz and 2 kHz (0..1; 0 on silence).
    pub mid_share: f32,
    /// Energy share above 2 kHz (0..1; 0 on silence).
    pub high_share: f32,
    /// Stereo side-to-mid RMS ratio (0 = mono, 1 = equal side and mid).
    pub side_mid_ratio: f32,
    /// L/R Pearson correlation below 100 Hz (-1..+1; +1 when silent).
    pub sub_correlation: f32,
}

/// Measurements for one section of a [`Chart`].
#[derive(Clone, Debug, PartialEq)]
pub struct SectionHearing {
    pub index: usize,
    pub name: &'static str,
    pub role: Role,
    pub span: Span,
    pub seconds: f32,
    pub sound: SpanHearing,
}

/// Duration-weighted measurements aggregated across all sections of one [`Role`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoleHearing {
    pub role: Role,
    pub sections: usize,
    pub seconds: f32,
    pub sound: SpanHearing,
}

/// Complete genre-blind acoustic report of a rendered [`Score`].
#[derive(Clone, Debug, PartialEq)]
pub struct Hearing {
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub crest_db: f32,
    /// Duration-weighted mean `Hard` LUFS minus `Quiet`/`Open` LUFS when both exist.
    pub hard_vs_quiet_lu: Option<f32>,
    /// Duration-weighted mean (second-half LUFS minus first-half LUFS) of `Lift`
    /// sections when present.
    pub lift_rise_lu: Option<f32>,
    /// Number of `Hard` sections whose integrated loudness is effectively silent.
    pub silent_hard_sections: usize,
    /// Total count of non-finite (`NaN` or infinite) samples in the render.
    pub non_finite_samples: usize,
    /// Wall-clock render time divided by rendered audio duration (`s/s`).
    pub render_cpu_ratio: f32,
    /// Rendered audio duration in seconds.
    pub duration_secs: f32,
    pub sections: Vec<SectionHearing>,
    pub roles: Vec<RoleHearing>,
}

impl Hearing {
    /// Looks up the aggregated reading for `role`, if present in the chart.
    pub fn role(&self, role: Role) -> Option<&RoleHearing> {
        self.roles.iter().find(|r| r.role == role)
    }
}

/// Genre-blind acoustic target bounds evaluated by [`Critique::of`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Targets {
    /// Maximum permissible true peak in dBTP.
    pub max_peak_dbtp: f32,
    /// Minimum LU contrast (`Hard` minus `Quiet`/`Open`) when both exist.
    pub min_hard_vs_quiet_lu: f32,
    /// Minimum crest factor (dB) on audible material.
    pub min_crest_db: f32,
    /// Maximum crest factor (dB) on audible material.
    pub max_crest_db: f32,
    /// Minimum L/R phase correlation below 100 Hz when sub energy is significant.
    pub min_sub_correlation: f32,
    /// Minimum low-band share before enforcing `min_sub_correlation`.
    pub min_sub_share_for_corr: f32,
    /// Maximum low-band share before flagging spectral tilt.
    pub max_low_share: f32,
    /// Maximum high-band share before flagging spectral tilt.
    pub max_high_share: f32,
}

impl Targets {
    pub const DEFAULT: Targets = Targets {
        max_peak_dbtp: -0.9,
        min_hard_vs_quiet_lu: 1.5,
        min_crest_db: 4.0,
        max_crest_db: 22.0,
        min_sub_correlation: 0.25,
        min_sub_share_for_corr: 0.08,
        max_low_share: 0.85,
        max_high_share: 0.70,
    };
}

impl Default for Targets {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A typed, genre-blind acoustic fault detected from a [`Hearing`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    NonFinite { count: usize },
    HotPeak { peak_dbtp: f32, target_dbtp: f32 },
    SilentHardSection { count: usize },
    FlatArc { hard_vs_quiet_lu: f32, min_lu: f32 },
    CrushedCrest { crest_db: f32, min_db: f32 },
    ExcessiveCrest { crest_db: f32, max_db: f32 },
    LowEndCancellation { sub_corr: f32, min_corr: f32 },
    SpectralTilt { low_share: f32, high_share: f32 },
}

/// Structured diagnosis of a [`Hearing`] against a [`Chart`] and [`Targets`].
#[derive(Clone, Debug, PartialEq)]
pub struct Critique {
    pub faults: Vec<Fault>,
}

impl Critique {
    /// Evaluates `hearing` against `chart` using [`Targets::DEFAULT`].
    pub fn of(hearing: &Hearing, chart: &Chart) -> Critique {
        Critique::with_targets(hearing, chart, Targets::DEFAULT)
    }

    /// Evaluates `hearing` against `chart` using explicit `targets`.
    pub fn with_targets(hearing: &Hearing, chart: &Chart, targets: Targets) -> Critique {
        let mut faults = Vec::new();
        if hearing.non_finite_samples > 0 {
            faults.push(Fault::NonFinite {
                count: hearing.non_finite_samples,
            });
        }
        if hearing.true_peak_dbtp > targets.max_peak_dbtp {
            faults.push(Fault::HotPeak {
                peak_dbtp: hearing.true_peak_dbtp,
                target_dbtp: targets.max_peak_dbtp,
            });
        }
        let has_hard = chart.sections.iter().any(|s| s.role == Role::Hard);
        if has_hard && hearing.silent_hard_sections > 0 {
            faults.push(Fault::SilentHardSection {
                count: hearing.silent_hard_sections,
            });
        }
        let has_quiet_or_open = chart
            .sections
            .iter()
            .any(|s| matches!(s.role, Role::Quiet | Role::Open));
        if has_hard
            && has_quiet_or_open
            && let Some(contrast) = hearing.hard_vs_quiet_lu
            && contrast < targets.min_hard_vs_quiet_lu
        {
            faults.push(Fault::FlatArc {
                hard_vs_quiet_lu: contrast,
                min_lu: targets.min_hard_vs_quiet_lu,
            });
        }
        let audible = hearing.integrated_lufs > SILENT_HARD_LUFS;
        if audible {
            if hearing.crest_db < targets.min_crest_db {
                faults.push(Fault::CrushedCrest {
                    crest_db: hearing.crest_db,
                    min_db: targets.min_crest_db,
                });
            } else if hearing.crest_db > targets.max_crest_db {
                faults.push(Fault::ExcessiveCrest {
                    crest_db: hearing.crest_db,
                    max_db: targets.max_crest_db,
                });
            }
            // Prefer Hard-section spectral/sub readings when present; fall back to all sections.
            let focus = hearing.role(Role::Hard).map(|r| r.sound);
            let overall = focus.unwrap_or_else(|| aggregate_sections(&hearing.sections));
            if overall.low_share >= targets.min_sub_share_for_corr
                && overall.sub_correlation < targets.min_sub_correlation
            {
                faults.push(Fault::LowEndCancellation {
                    sub_corr: overall.sub_correlation,
                    min_corr: targets.min_sub_correlation,
                });
            }
            if overall.low_share > targets.max_low_share
                || overall.high_share > targets.max_high_share
            {
                faults.push(Fault::SpectralTilt {
                    low_share: overall.low_share,
                    high_share: overall.high_share,
                });
            }
        }
        Critique { faults }
    }

    pub fn is_clean(&self) -> bool {
        self.faults.is_empty()
    }
}

/// Lowers and renders `score` offline and computes its genre-blind [`Hearing`].
pub fn listen<G: Group>(score: &Score<G>) -> Result<Hearing, Refused> {
    let started = Instant::now();
    let stereo = render(score, 0.0)?;
    let elapsed = started.elapsed().as_secs_f32();
    let rate = crate::pattern::lower::RATE as f32;
    let duration_secs = (stereo.len() / 2) as f32 / rate.max(1.0);
    let cpu_ratio = if duration_secs > 1e-6 {
        elapsed / duration_secs
    } else {
        0.0
    };
    Ok(listen_audio(&stereo, &score.chart, rate, cpu_ratio))
}

/// Computes a [`Hearing`] from already-rendered interleaved stereo audio
/// aligned to `chart` at sample rate `rate`.
pub fn listen_audio(stereo: &[f32], chart: &Chart, rate: f32, render_cpu_ratio: f32) -> Hearing {
    let non_finite_samples = stereo.iter().filter(|v| !v.is_finite()).count();
    let frames = stereo.len() / 2;
    let duration_secs = frames as f32 / rate.max(1.0);
    let whole = measure_span(stereo, rate);

    let bpm = chart.bpm.get();
    let mut sections = Vec::with_capacity(chart.sections.len());
    let mut lift_weighted = 0.0f64;
    let mut lift_secs = 0.0f64;

    for (index, sec) in chart.sections.iter().enumerate() {
        let a = frame(sec.span.from().to_f64(), bpm, rate).min(frames);
        let b = frame(sec.span.to().to_f64(), bpm, rate).min(frames).max(a);
        let slice = stereo.get(2 * a..2 * b).unwrap_or(&[]);
        let secs = (b - a) as f32 / rate.max(1.0);
        let sound = measure_span(slice, rate);
        if sec.role == Role::Lift && b > a + 64 {
            let mid = a + (b - a) / 2;
            let first = stereo.get(2 * a..2 * mid).unwrap_or(&[]);
            let second = stereo.get(2 * mid..2 * b).unwrap_or(&[]);
            let rise = loudness(second, rate) - loudness(first, rate);
            lift_weighted += f64::from(rise) * f64::from(secs);
            lift_secs += f64::from(secs);
        }
        sections.push(SectionHearing {
            index,
            name: sec.name,
            role: sec.role,
            span: sec.span,
            seconds: secs,
            sound,
        });
    }

    let mut roles = Vec::new();
    for role in ROLE_ORDER {
        let matching: Vec<&SectionHearing> =
            sections.iter().filter(|s| s.role == role).collect();
        if matching.is_empty() {
            continue;
        }
        let seconds: f32 = matching.iter().map(|s| s.seconds).sum();
        let sound = aggregate_refs(&matching);
        roles.push(RoleHearing {
            role,
            sections: matching.len(),
            seconds,
            sound,
        });
    }

    let hard_lufs = weighted_lufs(&sections, |r| r == Role::Hard);
    let quiet_lufs = weighted_lufs(&sections, |r| matches!(r, Role::Quiet | Role::Open));
    let hard_vs_quiet_lu = match (hard_lufs, quiet_lufs) {
        (Some(h), Some(q)) => Some(h - q),
        _ => None,
    };
    let lift_rise_lu = (lift_secs > 1e-6).then_some((lift_weighted / lift_secs) as f32);
    let silent_hard_sections = sections
        .iter()
        .filter(|s| s.role == Role::Hard && s.sound.lufs <= SILENT_HARD_LUFS)
        .count();

    Hearing {
        integrated_lufs: whole.lufs,
        true_peak_dbtp: whole.true_peak_dbtp,
        crest_db: whole.crest_db,
        hard_vs_quiet_lu,
        lift_rise_lu,
        silent_hard_sections,
        non_finite_samples,
        render_cpu_ratio,
        duration_secs,
        sections,
        roles,
    }
}

/// Measures all acoustic properties of an interleaved stereo slice at `rate`.
fn measure_span(stereo: &[f32], rate: f32) -> SpanHearing {
    if stereo.len() < 2 {
        return SpanHearing {
            lufs: -70.0,
            true_peak_dbtp: -120.0,
            crest_db: 0.0,
            low_share: 0.0,
            mid_share: 0.0,
            high_share: 0.0,
            side_mid_ratio: 0.0,
            sub_correlation: 1.0,
        };
    }

    let lufs = loudness(stereo, rate);
    let tp_amp = true_peak(stereo);
    let true_peak_dbtp = amp_db(tp_amp);
    let rms_amp = rms(stereo);
    let crest_db = if rms_amp > 1e-6 {
        (true_peak_dbtp - amp_db(rms_amp)).max(0.0)
    } else {
        0.0
    };

    let mut lp_low = Biquad::lowpass(rate, 120.0, 0.707);
    let mut lp_mid = Biquad::lowpass(rate, 2_000.0, 0.707);
    let mut sub_l1 = Biquad::lowpass(rate, 100.0, 0.707);
    let mut sub_l2 = Biquad::lowpass(rate, 100.0, 0.707);
    let mut sub_r1 = Biquad::lowpass(rate, 100.0, 0.707);
    let mut sub_r2 = Biquad::lowpass(rate, 100.0, 0.707);

    let (mut p_lo, mut p_mid, mut p_hi) = (0.0f64, 0.0f64, 0.0f64);
    let (mut mid_e, mut side_e) = (0.0f64, 0.0f64);
    let (mut sum_ll, mut sum_rr, mut sum_lr) = (0.0f64, 0.0f64, 0.0f64);

    let (pairs, _) = stereo.as_chunks::<2>();
    for &[l_raw, r_raw] in pairs {
        let l = if l_raw.is_finite() { l_raw } else { 0.0 };
        let r = if r_raw.is_finite() { r_raw } else { 0.0 };
        let m = 0.5 * (l + r);
        let s = 0.5 * (l - r);
        mid_e += f64::from(m) * f64::from(m);
        side_e += f64::from(s) * f64::from(s);

        let lo = lp_low.run(m);
        let lo_mid = lp_mid.run(m);
        let mid = lo_mid - lo;
        let hi = m - lo_mid;
        p_lo += f64::from(lo) * f64::from(lo);
        p_mid += f64::from(mid) * f64::from(mid);
        p_hi += f64::from(hi) * f64::from(hi);

        let sl = sub_l2.run(sub_l1.run(l));
        let sr = sub_r2.run(sub_r1.run(r));
        sum_ll += f64::from(sl) * f64::from(sl);
        sum_rr += f64::from(sr) * f64::from(sr);
        sum_lr += f64::from(sl) * f64::from(sr);
    }

    let total_band = p_lo + p_mid + p_hi;
    let (low_share, mid_share, high_share) = if total_band > 1e-12 {
        (
            (p_lo / total_band) as f32,
            (p_mid / total_band) as f32,
            (p_hi / total_band) as f32,
        )
    } else {
        (0.0, 0.0, 0.0)
    };
    let side_mid_ratio = if mid_e > 1e-12 {
        (side_e / mid_e).sqrt() as f32
    } else {
        0.0
    };
    let sub_denom = (sum_ll * sum_rr).sqrt();
    let sub_correlation = if sub_denom > 1e-12 {
        (sum_lr / sub_denom).clamp(-1.0, 1.0) as f32
    } else {
        1.0
    };

    SpanHearing {
        lufs,
        true_peak_dbtp,
        crest_db,
        low_share,
        mid_share,
        high_share,
        side_mid_ratio,
        sub_correlation,
    }
}

fn aggregate_sections(sections: &[SectionHearing]) -> SpanHearing {
    let refs: Vec<&SectionHearing> = sections.iter().collect();
    aggregate_refs(&refs)
}

fn aggregate_refs(sections: &[&SectionHearing]) -> SpanHearing {
    let total_secs: f64 = sections.iter().map(|s| f64::from(s.seconds.max(0.0))).sum();
    if total_secs <= 1e-9 {
        return SpanHearing {
            lufs: -70.0,
            true_peak_dbtp: -120.0,
            crest_db: 0.0,
            low_share: 0.0,
            mid_share: 0.0,
            high_share: 0.0,
            side_mid_ratio: 0.0,
            sub_correlation: 1.0,
        };
    }
    let wmean = |f: fn(&SpanHearing) -> f32| -> f32 {
        let acc: f64 = sections
            .iter()
            .map(|s| f64::from(f(&s.sound)) * f64::from(s.seconds.max(0.0)))
            .sum();
        (acc / total_secs) as f32
    };
    let true_peak_dbtp = sections
        .iter()
        .map(|s| s.sound.true_peak_dbtp)
        .fold(-120.0f32, f32::max);
    SpanHearing {
        lufs: wmean(|h| h.lufs),
        true_peak_dbtp,
        crest_db: wmean(|h| h.crest_db),
        low_share: wmean(|h| h.low_share),
        mid_share: wmean(|h| h.mid_share),
        high_share: wmean(|h| h.high_share),
        side_mid_ratio: wmean(|h| h.side_mid_ratio),
        sub_correlation: wmean(|h| h.sub_correlation),
    }
}

fn weighted_lufs(sections: &[SectionHearing], pred: impl Fn(Role) -> bool) -> Option<f32> {
    let (mut acc, mut secs) = (0.0f64, 0.0f64);
    for s in sections.iter().filter(|s| pred(s.role)) {
        let w = f64::from(s.seconds.max(0.0));
        acc += f64::from(s.sound.lufs) * w;
        secs += w;
    }
    (secs > 1e-6).then_some((acc / secs) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::draw::Takes;
    use crate::pattern::form::{Line as CurveLine, Placed};
    use crate::pattern::time::Q;
    use crate::pattern::line::{Intent, Line, Note};
    use crate::pattern::score::{Bpm, Struck, Vel};
    use crate::pattern::tower::{
        Arrangement, Band, BarChord, Plan, PlannedSection, RoleMask, Scale, Track, eight_oh_eight, electric,
        electronic,
    };
    use synth::instruments::Kind;
    use synth::instruments::node::Drum;

    /// Builds a compact 8-bar arrangement with Open (2 bars), Quiet (2 bars),
    /// Lift (2 bars), and Hard (2 bars) for fast, deterministic planted-fault
    /// tests.
    fn compact_arrangement() -> Arrangement {
        let spans = [
            ("open", Role::Open, 0, 2, 0.85),
            ("quiet", Role::Quiet, 2, 4, 0.85),
            ("lift", Role::Lift, 4, 6, 0.85),
            ("hard", Role::Hard, 6, 8, 0.85),
        ];
        let sections: Vec<PlannedSection> = spans
            .iter()
            .map(|&(name, role, a, b, energy)| PlannedSection {
                name,
                role,
                span: Span::new(Q::bars(a), Q::bars(b)).unwrap(),
                energy,
                active: RoleMask::ALL,
            })
            .collect();
        let plan = Plan::new(
            Bpm::whole(128).unwrap(),
            0,
            Scale::Aeolian,
            Q::bars(8),
            sections,
            vec![BarChord::default(); 8],
            Vec::new(),
        )
        .unwrap();

        // Steady rhythmic drums & bass across all 8 bars so velocity/desk
        // level cleanly controls the arc.
        let mut drums = Vec::new();
        let mut bass = Vec::new();
        let mut chords = Vec::new();
        for bar in 0..8i64 {
            let vel = Vel::pct::<90>();
            for beat in 0..4i64 {
                let at = Q::bars(bar).plus(Q::sixteenths(beat * 4)).unwrap();
                let drum = if beat % 2 == 0 {
                    Drum::Kick
                } else {
                    Drum::Snare
                };
                drums.push(Placed {
                    at,
                    len: Q::sixteenths(2),
                    v: Struck {
                        drum,
                        vel,
                        tune: 0.0,
                        roll: None,
                    },
                });
                bass.push(Placed {
                    at,
                    len: Q::sixteenths(3),
                    v: Note {
                        pitch: if beat % 2 == 0 { 36.0 } else { 43.0 },
                        vel,
                        intent: Intent::default(),
                    },
                });
            }
            for pitch in [48.0, 55.0, 60.0] {
                chords.push(Placed {
                    at: Q::bars(bar),
                    len: Q::BAR,
                    v: Note {
                        pitch,
                        vel,
                        intent: Intent::default(),
                    },
                });
            }
        }
        Arrangement {
            plan,
            tracks: vec![
                Track::new("drums", Line::Drums(drums)),
                Track::new("bass", Line::pitched(Kind::Bass, bass).unwrap()),
                Track::new("chords", Line::pitched(Kind::Chords, chords).unwrap()),
            ],
        }
    }

    #[test]
    fn planted_faults_are_detected_by_critique() {
        let arr = compact_arrangement();

        // (a) HotPeak: push ceiling to 0 dB and drive master makeup hard.
        let mut hot_band = eight_oh_eight();
        hot_band.desk.master.ceiling_db = 0.0;
        hot_band.desk.master.makeup_db = 16.0;
        let (hot_score, _) = hot_band.perform(&arr).unwrap();
        let hot_h = listen(&hot_score).unwrap();
        let hot_c = Critique::of(&hot_h, &hot_score.chart);
        assert!(
            hot_c
                .faults
                .iter()
                .any(|f| matches!(f, Fault::HotPeak { .. })),
            "expected HotPeak on boosted 0 dB ceiling mix: peak={:.2} dBTP, faults={:?}",
            hot_h.true_peak_dbtp,
            hot_c.faults
        );

        assert!(hot_c.faults.iter().any(|f| matches!(f, Fault::FlatArc { .. })));

        // (b) FlatArc: identical energy and velocity across Open, Quiet, Lift, Hard.
        let plain_band = eight_oh_eight();
        let (flat_score, _) = plain_band.perform(&arr).unwrap();
        let flat_h = listen(&flat_score).unwrap();
        let flat_c = Critique::of(&flat_h, &flat_score.chart);
        assert!(
            flat_c
                .faults
                .iter()
                .any(|f| matches!(f, Fault::FlatArc { .. })),
            "expected FlatArc on uniform arrangement: hard_vs_quiet={:?}, faults={:?}",
            flat_h.hard_vs_quiet_lu,
            flat_c.faults
        );

        // (c) SilentHardSection: mute the Hard section (bars 6..8) via Desk::level.
        let mut muted_band = eight_oh_eight();
        let mut lvl = CurveLine::new();
        lvl.to(Q::ZERO, 0.0).unwrap();
        lvl.to(Q::bars(6).minus(Q::ratio::<1, 32>()).unwrap(), 0.0)
            .unwrap();
        lvl.to(Q::bars(6), -96.0).unwrap();
        lvl.to(Q::bars(8), -96.0).unwrap();
        muted_band.desk.level = lvl;
        let (muted_score, _) = muted_band.perform(&arr).unwrap();
        let muted_h = listen(&muted_score).unwrap();
        let muted_c = Critique::of(&muted_h, &muted_score.chart);
        assert!(
            muted_h.silent_hard_sections >= 1
                && muted_c
                    .faults
                    .iter()
                    .any(|f| matches!(f, Fault::SilentHardSection { .. })),
            "expected SilentHardSection on muted Hard bars: silent={}, faults={:?}",
            muted_h.silent_hard_sections,
            muted_c.faults
        );

        eprintln!(
            "Planted faults verified: HotPeak={:.2} dBTP; FlatArc hard_vs_quiet={:+.2} LU; SilentHard count={}",
            hot_h.true_peak_dbtp,
            flat_h.hard_vs_quiet_lu.unwrap_or(0.0),
            muted_h.silent_hard_sections
        );
    }

    #[test]
    fn genre_blind_cross_band_listening() {
        let thall_arr = crate::pattern::thall::thall(&Takes::of(1), &Default::default())
            .unwrap()
            .lift()
            .unwrap();
        let dubstep_arr = crate::pattern::dubstep::dubstep(&Takes::of(1), &Default::default())
            .unwrap()
            .lift()
            .unwrap();
        let trap_arr = crate::pattern::trap::trap(
            &Takes::of(1),
            &crate::pattern::trap::TrapSettings {
                length: crate::pattern::settings::Length::new(crate::pattern::settings::Length::LO).unwrap(),
                ..Default::default()
            },
        )
            .unwrap()
            .lift()
            .unwrap();

        let pairs: [(&str, Arrangement, Band); 3] = [
            ("thall -> electronic", thall_arr, electronic()),
            ("dubstep -> electric", dubstep_arr, electric()),
            ("trap -> eight_oh_eight", trap_arr, eight_oh_eight()),
        ];

        for (label, arr, band) in pairs {
            let (score, _) = band.perform(&arr).unwrap();
            let h = listen(&score).unwrap();
            assert_eq!(h.non_finite_samples, 0, "{label}: non-finite samples");
            assert_eq!(
                h.silent_hard_sections, 0,
                "{label}: silent hard sections: {:?}",
                h.sections
            );
            assert!(
                h.render_cpu_ratio < 1.0,
                "{label}: render too slow ({:.3} s/s)",
                h.render_cpu_ratio
            );
            assert_eq!(h.sections.len(), score.chart.sections.len());
            assert!(!h.roles.is_empty(), "{label}: role summary present");
            eprintln!(
                "Cross-band {label}: lufs={:.1}, tp={:.2} dBTP, crest={:.1} dB, hard_vs_quiet={:?}, cpu={:.3} s/s",
                h.integrated_lufs,
                h.true_peak_dbtp,
                h.crest_db,
                h.hard_vs_quiet_lu,
                h.render_cpu_ratio
            );
        }
    }
}
