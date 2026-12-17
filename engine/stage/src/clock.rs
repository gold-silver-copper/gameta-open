//! The one clock: demo time, and the beat and bar it falls on by a tempo
//! map. Pictures, scenes and the score read the same [`Clock`], so a beat
//! hit in the picture lands on the beat heard.

/// A stretch of steady tempo: from `bar` on, `bpm` quarter notes a minute
/// in bars of `beats`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    pub bar: f64,
    pub bpm: f64,
    pub beats: f64,
}

/// Tempo changes in bar order; the first starts at bar 0.
#[derive(Clone, Debug, PartialEq)]
pub struct TempoMap {
    pub tempos: Vec<Tempo>,
}

impl TempoMap {
    /// One tempo throughout, in 4/4.
    pub fn steady(bpm: f64) -> TempoMap {
        TempoMap {
            tempos: vec![Tempo {
                bar: 0.0,
                bpm,
                beats: 4.0,
            }],
        }
    }

    /// Each tempo with the second it starts.
    fn spans(&self) -> impl Iterator<Item = (f64, Tempo)> + '_ {
        let mut start = 0.0;
        let mut prev: Option<Tempo> = None;
        self.tempos.iter().map(move |&tp| {
            if let Some(p) = prev {
                start += (tp.bar - p.bar) * p.beats * 60.0 / p.bpm.max(1.0);
            }
            prev = Some(tp);
            (start, tp)
        })
    }

    /// The bar (fractional, from 0) at `seconds`.
    pub fn bar_at(&self, seconds: f64) -> f64 {
        let mut last = (
            0.0,
            Tempo {
                bar: 0.0,
                bpm: 120.0,
                beats: 4.0,
            },
        );
        for (start, tp) in self.spans() {
            if start > seconds {
                break;
            }
            last = (start, tp);
        }
        let (start, tp) = last;
        tp.bar + (seconds - start) * tp.bpm.max(1.0) / 60.0 / tp.beats.max(1.0)
    }

    /// The second bar `bar` starts.
    pub fn seconds_at(&self, bar: f64) -> f64 {
        let mut last = (
            0.0,
            Tempo {
                bar: 0.0,
                bpm: 120.0,
                beats: 4.0,
            },
        );
        for (start, tp) in self.spans() {
            if tp.bar > bar {
                break;
            }
            last = (start, tp);
        }
        let (start, tp) = last;
        start + (bar - tp.bar) * tp.beats * 60.0 / tp.bpm.max(1.0)
    }

    /// The clock at demo time `t`.
    pub fn clock(&self, t: f64) -> Clock {
        let bar = self.bar_at(t);
        let beats = self
            .tempos
            .iter()
            .rev()
            .find(|tp| tp.bar <= bar)
            .map(|tp| tp.beats)
            .unwrap_or(4.0);
        let beat = bar.fract() * beats;
        Clock {
            t,
            bar,
            beat,
            pulse: (-beat.fract() * 6.0).exp() as f32,
        }
    }
}

/// Where the demo is: seconds, the bar (fractional, from 0), the beat in
/// that bar (fractional, from 0) and a pulse that is 1 on each beat and
/// decays after it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    pub t: f64,
    pub bar: f64,
    pub beat: f64,
    pub pulse: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_and_seconds_agree_across_tempo_changes() {
        let map = TempoMap {
            tempos: vec![
                Tempo {
                    bar: 0.0,
                    bpm: 120.0,
                    beats: 4.0,
                },
                Tempo {
                    bar: 8.0,
                    bpm: 90.0,
                    beats: 3.0,
                },
            ],
        };
        assert!((map.seconds_at(8.0) - 16.0).abs() < 1e-9);
        assert!(
            (map.bar_at(16.0 + 2.0) - 9.0).abs() < 1e-9,
            "a bar of three at 90 is two seconds"
        );
        for bar in [0.5, 3.0, 8.0, 11.25] {
            assert!((map.bar_at(map.seconds_at(bar)) - bar).abs() < 1e-9);
        }
        let c = map.clock(0.5);
        assert!((c.beat - 1.0).abs() < 1e-9 && (c.pulse - 1.0).abs() < 1e-6);
    }
}
