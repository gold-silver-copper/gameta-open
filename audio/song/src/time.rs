//! Exact musical time and the one map from beats to song frames.

use std::cmp::Ordering;
use std::num::NonZeroU32;

/// The frame horizon: no song or engine frame is ever at or beyond it. A
/// time that would reach it is refused, so frame arithmetic below it (sums,
/// differences, signed positions) never overflows, saturates or clamps.
/// 2^62 frames is about three million years at 48 kHz.
pub const HORIZON: u64 = 1 << 62;

/// Why a time could not be made. Nothing in time saturates: it is exact or refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeError {
    /// A reduced numerator that does not fit `i64` or denominator that does not fit `u32`.
    Overflow,
    ZeroDenominator,
    /// A tempo of zero.
    ZeroTempo,
    /// A beat before the map's origin.
    BeforeOrigin,
    /// A frame at or beyond [`HORIZON`].
    FrameOverflow,
    /// A map with no segments, a zero rate, a first segment not at the origin,
    /// segments not strictly increasing, or a ramp with no end.
    BadMap,
}

/// A position or length in beats: `num / den`, always reduced, `den > 0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Beat {
    num: i64,
    den: NonZeroU32,
}

const fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

impl Beat {
    pub const ZERO: Beat = Beat::whole(0);

    /// `n` parts of a beat cut into `D`: the positions and lengths a writer
    /// states (`parts::<4>(n)` is `n` sixteenths, `parts::<3>(n)` eighth
    /// triplets, `parts::<1>(n)` whole beats), a literal or counted. Total:
    /// reducing never grows the numerator, and a zero `D` does not compile.
    ///
    /// ```compile_fail
    /// const B: song::Beat = song::Beat::parts::<0>(1);
    /// ```
    pub const fn parts<const D: u32>(n: i64) -> Beat {
        const { assert!(D != 0, "zero denominator") };
        // D != 0, so 1 <= g <= D and D / g >= 1; |n / g| <= |n|.
        let g = gcd(n.unsigned_abs() as u128, D as u128);
        let den = match NonZeroU32::new((D as u128 / g) as u32) {
            Some(d) => d,
            None => NonZeroU32::MIN,
        };
        Beat {
            num: (n as i128 / g as i128) as i64,
            den,
        }
    }

    pub fn ratio(num: i64, den: u32) -> Result<Beat, TimeError> {
        if den == 0 {
            return Err(TimeError::ZeroDenominator);
        }
        Beat::reduce(i128::from(num), u128::from(den))
    }

    pub const fn whole(n: i64) -> Beat {
        Beat {
            num: n,
            den: NonZeroU32::MIN,
        }
    }

    /// Reduce a widened intermediate, then narrow it or refuse.
    fn reduce(num: i128, den: u128) -> Result<Beat, TimeError> {
        let g = gcd(num.unsigned_abs(), den).max(1);
        let den = u32::try_from(den / g).map_err(|_| TimeError::Overflow)?;
        let g = i128::try_from(g).map_err(|_| TimeError::Overflow)?;
        let num = i64::try_from(num / g).map_err(|_| TimeError::Overflow)?;
        let den = NonZeroU32::new(den).ok_or(TimeError::ZeroDenominator)?;
        Ok(Beat { num, den })
    }

    pub fn num(self) -> i64 {
        self.num
    }

    pub fn den(self) -> u32 {
        self.den.get()
    }

    pub fn checked_add(self, o: Beat) -> Result<Beat, TimeError> {
        let n = i128::from(self.num) * i128::from(o.den.get())
            + i128::from(o.num) * i128::from(self.den.get());
        Beat::reduce(n, u128::from(self.den.get()) * u128::from(o.den.get()))
    }

    pub fn checked_sub(self, o: Beat) -> Result<Beat, TimeError> {
        let n = i128::from(self.num) * i128::from(o.den.get())
            - i128::from(o.num) * i128::from(self.den.get());
        Beat::reduce(n, u128::from(self.den.get()) * u128::from(o.den.get()))
    }

    pub fn checked_mul(self, o: Beat) -> Result<Beat, TimeError> {
        let n = i128::from(self.num) * i128::from(o.num);
        Beat::reduce(n, u128::from(self.den.get()) * u128::from(o.den.get()))
    }

    pub fn checked_div(self, o: Beat) -> Result<Beat, TimeError> {
        if o.num == 0 {
            return Err(TimeError::ZeroDenominator);
        }
        let sign = if o.num < 0 { -1 } else { 1 };
        let n = i128::from(self.num) * i128::from(o.den.get()) * sign;
        Beat::reduce(
            n,
            u128::from(self.den.get()) * u128::from(o.num.unsigned_abs()),
        )
    }

    pub fn to_f64(self) -> f64 {
        self.num as f64 / f64::from(self.den.get())
    }
}

impl Ord for Beat {
    fn cmp(&self, o: &Beat) -> Ordering {
        (i128::from(self.num) * i128::from(o.den.get()))
            .cmp(&(i128::from(o.num) * i128::from(self.den.get())))
    }
}

impl PartialOrd for Beat {
    fn partial_cmp(&self, o: &Beat) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// Where the score is: jumps on a seek and at a loop turn. Always below [`HORIZON`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SongFrame(pub u64);

/// Engine time: only ever moves forward. Always below [`HORIZON`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct EngineFrame(pub u64);

fn below_horizon(f: u64) -> Result<u64, TimeError> {
    if f < HORIZON {
        Ok(f)
    } else {
        Err(TimeError::FrameOverflow)
    }
}

impl SongFrame {
    pub fn checked_add(self, frames: u64) -> Result<SongFrame, TimeError> {
        let f = self.0.checked_add(frames).ok_or(TimeError::FrameOverflow)?;
        below_horizon(f).map(SongFrame)
    }
}

impl EngineFrame {
    pub fn checked_add(self, frames: u64) -> Result<EngineFrame, TimeError> {
        let f = self.0.checked_add(frames).ok_or(TimeError::FrameOverflow)?;
        below_horizon(f).map(EngineFrame)
    }
}

/// Tempo in milli-beats per minute. A ramp is linear in beats across its segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tempo {
    Hold { mbpm: NonZeroU32 },
    Ramp { from: NonZeroU32, to: NonZeroU32 },
}

impl Tempo {
    pub fn hold(mbpm: u32) -> Result<Tempo, TimeError> {
        let mbpm = NonZeroU32::new(mbpm).ok_or(TimeError::ZeroTempo)?;
        Ok(Tempo::Hold { mbpm })
    }

    pub fn ramp(from: u32, to: u32) -> Result<Tempo, TimeError> {
        let zero = TimeError::ZeroTempo;
        Ok(Tempo::Ramp {
            from: NonZeroU32::new(from).ok_or(zero)?,
            to: NonZeroU32::new(to).ok_or(zero)?,
        })
    }
}

/// A non-negative number of frames as an exact reduced fraction (`den > 0`).
/// A ramp's frames are irrational, so they enter at 2^-64 frame; a hold's are exact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frames {
    num: i128,
    den: i128,
}

/// Fractional bits of a ramp's frames, and of a sum whose exact denominator does not fit.
const FINE: u32 = 64;

impl Frames {
    const ZERO: Frames = Frames { num: 0, den: 1 };

    fn new(num: i128, den: i128) -> Result<Frames, TimeError> {
        if den <= 0 || num < 0 {
            return Err(TimeError::FrameOverflow);
        }
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()).max(1);
        let g = i128::try_from(g).map_err(|_| TimeError::FrameOverflow)?;
        Ok(Frames {
            num: num / g,
            den: den / g,
        })
    }

    fn exact_sum(self, o: Frames) -> Option<Frames> {
        let g = i128::try_from(gcd(self.den.unsigned_abs(), o.den.unsigned_abs())).ok()?;
        let den = (self.den / g.max(1)).checked_mul(o.den)?;
        let a = self.num.checked_mul(den / self.den)?;
        let b = o.num.checked_mul(den / o.den)?;
        Frames::new(a.checked_add(b)?, den).ok()
    }

    /// This value at 2^-64 frame, rounded half up (a fraction whose denominator
    /// is too wide for that goes through `f64`, about 2^-53 frame).
    fn fine(self) -> Result<i128, TimeError> {
        let whole = self.num / self.den;
        let rest = self.num % self.den;
        let exact = rest
            .checked_mul(1 << FINE)
            .and_then(|r| r.checked_add(self.den / 2))
            .map(|x| x / self.den);
        let frac = match exact {
            Some(f) => f,
            None => (rest as f64 / self.den as f64 * 2f64.powi(FINE as i32)).round() as i128,
        };
        whole
            .checked_mul(1 << FINE)
            .and_then(|w| w.checked_add(frac))
            .ok_or(TimeError::FrameOverflow)
    }

    /// The exact sum, or, if its reduced denominator does not fit, the sum at 2^-64 frame.
    fn plus(self, o: Frames) -> Result<Frames, TimeError> {
        match self.exact_sum(o) {
            Some(s) => Ok(s),
            None => {
                let n = self.fine()?.checked_add(o.fine()?);
                Frames::new(n.ok_or(TimeError::FrameOverflow)?, 1 << FINE)
            }
        }
    }

    /// Round once, half up.
    fn round(self) -> Result<u64, TimeError> {
        let whole = self.num / self.den;
        let rem = self.num % self.den;
        // `rem >= den / 2`, without doubling a number that may be near `i128::MAX`.
        let up = i128::from(rem >= self.den - rem);
        u64::try_from(whole + up).map_err(|_| TimeError::FrameOverflow)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Seg {
    at: Beat,
    len: Option<Beat>,
    tempo: Tempo,
    /// Frames from the origin to the segment's start.
    start: Frames,
}

/// Beats to song frames at one sample rate. Segment starts are kept exactly
/// (a hold's frames are a fraction; after a ramp, 2^-64 frame) and an
/// absolute position is rounded to a frame once, half up.
#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    rate: u32,
    origin: (Beat, SongFrame),
    segs: Vec<Seg>,
}

/// One tempo segment, for a function of song frames that follows the beats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Segment {
    /// Its start beat, and its length in beats (none for the last).
    pub at: Beat,
    pub len: Option<Beat>,
    pub tempo: Tempo,
    /// Where it starts: a whole song frame and a fraction.
    pub from: (u64, f64),
}

impl TempoMap {
    /// `segs` start at the origin's beat and strictly increase; the last may not ramp.
    pub fn anchored(
        rate: u32,
        origin: (Beat, SongFrame),
        segs: &[(Beat, Tempo)],
    ) -> Result<TempoMap, TimeError> {
        let first = segs.first().ok_or(TimeError::BadMap)?;
        if rate == 0 || first.0 != origin.0 {
            return Err(TimeError::BadMap);
        }
        below_horizon(origin.1.0)?;
        let mut out: Vec<Seg> = Vec::with_capacity(segs.len());
        let mut start = Frames::ZERO;
        for (i, &(at, tempo)) in segs.iter().enumerate() {
            let len = match segs.get(i + 1) {
                Some(&(next, _)) if next > at => Some(next.checked_sub(at)?),
                Some(_) => return Err(TimeError::BadMap),
                None if matches!(tempo, Tempo::Ramp { .. }) => return Err(TimeError::BadMap),
                None => None,
            };
            let seg = Seg {
                at,
                len,
                tempo,
                start,
            };
            if let Some(len) = len {
                start = start.plus(offset(rate, &seg, len)?)?;
            }
            out.push(seg);
        }
        Ok(TempoMap {
            rate,
            origin,
            segs: out,
        })
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The song frame of a beat, rounded half up once from its exact position.
    pub fn frame(&self, b: Beat) -> Result<SongFrame, TimeError> {
        if b < self.origin.0 {
            return Err(TimeError::BeforeOrigin);
        }
        let i = self.segs.partition_point(|s| s.at <= b).saturating_sub(1);
        let seg = self.segs.get(i).ok_or(TimeError::BeforeOrigin)?;
        let at = seg
            .start
            .plus(offset(self.rate, seg, b.checked_sub(seg.at)?)?)?;
        self.origin.1.checked_add(at.round()?)
    }

    /// Frames a beat lasts at beat `b`, unrounded: how fast the beats go
    /// there (a ramp's tempo at that beat).
    pub fn frames_per_beat(&self, b: Beat) -> Result<f64, TimeError> {
        if b < self.origin.0 {
            return Err(TimeError::BeforeOrigin);
        }
        let i = self.segs.partition_point(|s| s.at <= b).saturating_sub(1);
        let seg = self.segs.get(i).ok_or(TimeError::BeforeOrigin)?;
        let mbpm = match seg.tempo {
            Tempo::Hold { mbpm } => f64::from(mbpm.get()),
            Tempo::Ramp { from, to } => {
                let len = seg.len.ok_or(TimeError::BadMap)?.to_f64();
                let x = b.checked_sub(seg.at)?.to_f64() / len.max(f64::MIN_POSITIVE);
                f64::from(from.get()) + (f64::from(to.get()) - f64::from(from.get())) * x
            }
        };
        Ok(f64::from(self.rate) * 60_000.0 / mbpm)
    }

    /// The beat of the map's origin.
    pub(crate) fn origin_beat(&self) -> Beat {
        self.origin.0
    }

    /// The segments, each with where it starts in song frames unrounded.
    pub(crate) fn segments(&self) -> Result<Vec<Segment>, TimeError> {
        self.segs
            .iter()
            .map(|s| {
                Ok(Segment {
                    at: s.at,
                    len: s.len,
                    tempo: s.tempo,
                    from: self.split(s.start)?,
                })
            })
            .collect()
    }

    /// Frames from the origin, as a whole song frame below the horizon and a fraction.
    fn split(&self, f: Frames) -> Result<(u64, f64), TimeError> {
        let whole = u64::try_from(f.num / f.den).map_err(|_| TimeError::FrameOverflow)?;
        let frac = (f.num % f.den) as f64 / f.den as f64;
        Ok((self.origin.1.checked_add(whole)?.0, frac))
    }

    /// The song frame of a beat, not rounded, as a whole frame below the
    /// horizon and a fraction (for a function of song frames that must agree
    /// with the beats it came from, like an oscillator's phase).
    pub(crate) fn exact_frame(&self, b: Beat) -> Result<(u64, f64), TimeError> {
        if b < self.origin.0 {
            return Err(TimeError::BeforeOrigin);
        }
        let i = self.segs.partition_point(|s| s.at <= b).saturating_sub(1);
        let seg = self.segs.get(i).ok_or(TimeError::BeforeOrigin)?;
        let at = seg
            .start
            .plus(offset(self.rate, seg, b.checked_sub(seg.at)?)?)?;
        self.split(at)
    }
}

/// The ramp's one closed form: frames from a ramp's start to `x` beats into it,
/// for a ramp of `len` beats from `from` to `to` milli-bpm at `rate` frames a second.
/// With `k = (to - from) / len`, it is `rate * 60000 / k * ln(1 + k x / from)`.
pub(crate) fn ramp_frames(rate: u32, from: u32, to: u32, len: f64, x: f64) -> f64 {
    let (t0, t1, sr) = (f64::from(from), f64::from(to), f64::from(rate));
    if from == to {
        return sr * 60_000.0 * x / t0;
    }
    let k = (t1 - t0) / len;
    sr * 60_000.0 / k * (k * x / t0).ln_1p()
}

/// Frames from a segment's start to `delta` beats into it.
fn offset(rate: u32, seg: &Seg, delta: Beat) -> Result<Frames, TimeError> {
    match seg.tempo {
        Tempo::Hold { mbpm } => {
            // delta beats at mbpm: delta * 60000 * rate / mbpm frames, exactly.
            let n = i128::from(delta.num)
                .checked_mul(60_000 * i128::from(rate))
                .ok_or(TimeError::FrameOverflow)?;
            Frames::new(n, i128::from(delta.den.get()) * i128::from(mbpm.get()))
        }
        Tempo::Ramp { from, to } => {
            let len = seg.len.ok_or(TimeError::BadMap)?.to_f64();
            let f = ramp_frames(rate, from.get(), to.get(), len, delta.to_f64());
            if !f.is_finite() || f < 0.0 || f >= HORIZON as f64 {
                return Err(TimeError::FrameOverflow);
            }
            Frames::new((f * 2f64.powi(FINE as i32)).round() as i128, 1 << FINE)
        }
    }
}
