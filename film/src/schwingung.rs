//! SCHWINGUNG's voices: what sounds and what is shown are the same
//! numbers. `voices(scene, t, len)` gives, for a scene of the film at `t`
//! seconds into it, up to four oscillations: the score synthesises them,
//! and the scene's shader receives them as its uniform `u.v[0..4]`
//! (`vec4(freq, amp, phase, param)`), so the sand on the plate settles
//! into the mode of the note you hear.
//!
//! What each scene's voices mean (`freq` in Hz as heard, `amp` 0..1,
//! `phase` in cycles since the scene began, `param` per scene):
//!
//! - 00 titel: v0, v1 two pure tones; an oscilloscope draws their Lissajous
//!   figure (ratio of freqs, phase difference).
//! - 01 pendel: v0 the pendulum: freq its swing rate (about 0.5-1 Hz, heard
//!   as the escapement's tick), amp its swing (rad), phase its cycles. v1:
//!   param the Foucault pendulum's plane angle (rad).
//! - 02 stimmgabel: v0 the fork's note; amp its loudness. The prongs move
//!   at freq slowed for the eye (the shader divides).
//! - 03 chladni: v0 the bowed note; param the mode k (0..7) into the table
//!   (n,m) = (1,2) (2,3) (1,4) (3,4) (2,5) (3,5) (4,5) (5,6); amp how far
//!   the sand has settled (0 scattered, 1 on the nodal lines).
//! - 04 orgelpfeife: v0 the fundamental; param the harmonic sounding (1..5).
//! - 05 fourier: v0..v3 the four partials being summed (freq, amp), the
//!   analyser's cranks turning at their ratios.
//! - 06 resonanz: v0 the drive: freq heard, param the structure's natural
//!   frequency over the drive's (1 = resonance); amp its swing.
//! - 07 schwingkreis: v0 the LC circuit's note; phase its cycle (energy
//!   moves coil to capacitor and back twice a cycle); amp the energy.
//! - 08 antenne: v0 the spark rate; v1 the radiated wave's note; phase.
//! - 09 laser: v0 the cavity's mode: param its number (half-waves between
//!   the mirrors), amp the light's build-up.
//! - 10 atom: v0 the state: param n*100 + l*10 + m; v1 the state it jumps
//!   to (same code), amp the jump's progress (0..1), freq the photon's note.
//! - 11 gravitation: v0 the chirp: freq rising, amp, phase the orbits'
//!   cycles, param the separation (1 far .. 0 merged).
//!
//! The composition (A minor, 120 bpm, a bar of 2 s) is physics read aloud:
//! the title's ratios are consonances, the pendulum ticks the beat, the
//! plate's notes are its mode frequencies, the pipe and the laser climb
//! harmonic series, the atom sings hydrogen's lines. Every `phase` is the
//! running integral of its `freq` (worked out in closed form, in double
//! precision), so a shader that turns by it never jumps.

mod score;
#[cfg(test)]
mod tests;

/// One oscillation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voice {
    pub freq: f32,
    pub amp: f32,
    pub phase: f32,
    pub param: f32,
}

pub const VOICES: usize = 4;

/// A bar at the film's 120 bpm, in seconds.
const BAR: f64 = 2.0;
const A2: f64 = 110.0;
const A3: f64 = 220.0;

/// The title's intervals, a bar each: unison, octave, fifth, fourth, major
/// third, major sixth, minor third, octave.
const TITLE: [(f64, f64); 8] = [(1.0, 1.0), (2.0, 1.0), (3.0, 2.0), (4.0, 3.0), (5.0, 4.0), (5.0, 3.0), (6.0, 5.0), (2.0, 1.0)];
/// How far the title's upper tone sits off the exact ratio (Hz): the
/// figure turns slowly, as on a real oscilloscope.
const DRIFT: f64 = 0.1;

/// The pendulum's swing rate: a tick each half swing, one a beat.
const PENDULUM: f64 = 1.0;
/// The Foucault pendulum (67 m, as in the Panthéon): its swing rate, and
/// how fast its plane turns here (a third of a half turn in a scene).
const FOUCAULT: f64 = 1.0 / 16.4;
const FOUCAULT_TURN: f64 = std::f64::consts::PI / 3.0 / 20.0;

/// The fork: concert A, struck at these times, ringing down in `FORK_DECAY` s (1/e).
const FORK: f64 = 440.0;
pub(crate) const FORK_STRIKES: [f64; 2] = [0.0, 8.0];
const FORK_DECAY: f64 = 4.0;

/// Chladni's square plate: the modes the shader draws (n, m), the plate's
/// lowest mode in the table at `CHLADNI_BASE` Hz, and the melody (one mode
/// a bar).
pub(crate) const CHLADNI: [(u32, u32); 8] = [(1, 2), (2, 3), (1, 4), (3, 4), (2, 5), (3, 5), (4, 5), (5, 6)];
const CHLADNI_BASE: f64 = 82.41;
const CHLADNI_TUNE: [usize; 12] = [0, 1, 2, 1, 3, 2, 4, 5, 6, 4, 5, 7];

/// The organ pipe's fundamental (an open pipe about 1.5 m long).
const PIPE: f64 = A2;

/// Fourier's roots (A F C G A, two bars each) and when each partial joins.
const FOURIER_ROOTS: [f64; 5] = [110.0, 87.31, 130.81, 98.0, 110.0];
const FOURIER_STEP: f64 = 4.0;

/// The resonating structure: its natural frequency and its quality.
const RESONANCE: f64 = 220.0;
const QUALITY: f64 = 5.0;

/// The LC circuit's tune, a bar a note, the capacitor turned between them.
const LC_TUNE: [f64; 10] = [220.0, 261.63, 329.63, 293.66, 246.94, 220.0, 196.0, 220.0, 261.63, 220.0];
const LC_GLIDE: f64 = 0.35;

/// Hertz's sparks: rate changes (s, Hz: eighths, triplets, sixteenths) and
/// the radiated wave's tune, a bar a note.
const SPARKS: [(f64, f64); 3] = [(0.0, 4.0), (12.0, 6.0), (16.0, 8.0)];
const RADIO_TUNE: [f64; 10] = [440.0, 659.26, 587.33, 523.25, 493.88, 523.25, 587.33, 659.26, 783.99, 880.0];
/// How fast a spark's damped wave dies (1/e, s).
pub(crate) const SPARK_RING: f64 = 0.09;

/// The laser cavity's mode spacing c/2L (heard), and its first mode.
const CAVITY: f64 = 55.0;
const CAVITY_FIRST: u32 = 3;

/// Hydrogen's Rydberg frequency, transposed so H-alpha (3 to 2) is A3.
pub(crate) const RYDBERG: f64 = A3 * 36.0 / 5.0;
/// The atom's states (n, l, m), one jump a bar: excited and falling
/// through the Balmer lines (whose rings make a chord), then Lyman.
pub(crate) const ATOM: [(u32, u32, u32); 13] = [
    (1, 0, 0),
    (3, 1, 0),
    (2, 0, 0),
    (4, 1, 1),
    (2, 0, 0),
    (5, 1, 0),
    (2, 0, 0),
    (6, 1, 1),
    (2, 0, 0),
    (3, 1, 0),
    (1, 0, 0),
    (2, 1, 0),
    (1, 0, 0),
];
/// When in its bar a jump starts and how long it takes (s).
pub(crate) const JUMP_AT: f64 = 0.5;
pub(crate) const JUMP_TAKES: f64 = 0.4;

/// The black holes' chirp (GW150914's band): from `GW_LOW` Hz, coalescing
/// at `GW_COALESCE` s, merged at `GW_MERGE` Hz, then ringing down.
const GW_LOW: f64 = 35.0;
const GW_COALESCE: f64 = 20.0;
const GW_MERGE: f64 = 250.0;
const GW_RING: f64 = 1.2;

/// A photon's frequency (Hz as heard) for a jump between levels `a` and `b`.
pub(crate) fn photon(a: u32, b: u32) -> f64 {
    let e = |n: u32| 1.0 / f64::from(n.max(1)).powi(2);
    RYDBERG * (e(a) - e(b)).abs()
}

/// The frequency (Hz) of Chladni mode `k`: proportional to (n + 2m)².
pub(crate) fn chladni(k: usize) -> f64 {
    let (n, m) = CHLADNI.get(k).copied().unwrap_or((1, 2));
    CHLADNI_BASE * f64::from((n + 2 * m).pow(2)) / 25.0
}

/// The bar `t` is in (at most `last`) and how far into it.
fn bar(t: f64, last: usize) -> (usize, f64) {
    let b = ((t / BAR).floor().max(0.0) as usize).min(last);
    (b, t - b as f64 * BAR)
}

/// Which plate mode sounds at `t`, and for how long it has.
pub(crate) fn chladni_note(t: f64) -> (usize, f64) {
    let (b, tau) = bar(t, CHLADNI_TUNE.len() - 1);
    (CHLADNI_TUNE.get(b).copied().unwrap_or(0), tau)
}

/// The atom's jump at `t`: from, to, and how far into its bar.
pub(crate) fn atom_jump(t: f64) -> ((u32, u32, u32), (u32, u32, u32), f64) {
    let (b, tau) = bar(t, ATOM.len() - 2);
    let at = |i: usize| ATOM.get(i).copied().unwrap_or((1, 0, 0));
    (at(b), at(b + 1), tau)
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The phase a glide from `a` to `b` Hz over `g` s has made after `u` s
/// (exponential in frequency, so even in pitch).
fn glided(a: f64, b: f64, g: f64, u: f64) -> f64 {
    if a > 0.0 && b > 0.0 && (b / a - 1.0).abs() > 1e-9 {
        let k = (b / a).ln() / g;
        a * ((k * u).exp() - 1.0) / k
    } else {
        a * u + (b - a) * u * u / (2.0 * g)
    }
}

/// A tune of notes `(start s, Hz)` in time order (the first sounding from
/// 0), each reached by a glide of `g` s (shorter than any note): the
/// frequency at `t` and the phase made since 0, in cycles.
fn line(notes: &[(f64, f64)], g: f64, t: f64) -> (f64, f64) {
    let t = t.max(0.0);
    let mut f = notes.first().map_or(0.0, |n| n.1);
    let (mut phase, mut at) = (0.0, 0.0);
    for &(start, to) in notes.iter().skip(1) {
        if t <= start {
            break;
        }
        phase += f * (start - at);
        let u = (t - start).min(g);
        if g > 0.0 && u < g {
            return (f * (to / f.max(1e-9)).powf(u / g), phase + glided(f, to, g, u));
        }
        phase += if g > 0.0 { glided(f, to, g, g) } else { 0.0 };
        (f, at) = (to, start + g.max(0.0));
    }
    (f, phase + f * (t - at))
}

/// A tune of one note a bar.
fn bars<const N: usize>(tune: [f64; N]) -> [(f64, f64); N] {
    let mut notes = [(0.0, 0.0); N];
    for (i, (n, f)) in notes.iter_mut().zip(tune).enumerate() {
        *n = (i as f64 * BAR, f);
    }
    notes
}

fn voice(freq: f64, amp: f64, phase: f64, param: f64) -> Voice {
    Voice { freq: freq as f32, amp: amp as f32, phase: phase as f32, param: param as f32 }
}

struct ChirpConsts {
    merge: f64,
    a: f64,
    tc_625: f64,
    phase_merge: f64,
    far: f64,
}

static CHIRP: std::sync::LazyLock<ChirpConsts> = std::sync::LazyLock::new(|| {
    let tc = GW_COALESCE;
    let far = (GW_LOW / GW_MERGE).powf(2.0 / 3.0);
    let merge = tc - tc * far.powi(4);
    let a = GW_LOW * tc.powf(0.375);
    let tc_625 = tc.powf(0.625);
    let phase_merge = a * 1.6 * (tc_625 - (tc - merge).powf(0.625));
    ChirpConsts { merge, a, tc_625, phase_merge, far }
});

/// The black holes' chirp at `t`: frequency, phase, `near`, and when they merge.
fn chirp(t: f64) -> (f64, f64, f64, f64) {
    // f = GW_LOW (tc / (tc - t))^(3/8): the Newtonian inspiral.
    let c = &*CHIRP;
    let tc = GW_COALESCE;
    if t < c.merge {
        let rem = tc - t;
        let rem_m375 = rem.powf(-0.375);
        let phase = c.a * 1.6 * (c.tc_625 - rem * rem_m375);
        // (GW_LOW / f)^(2/3) = (rem / tc)^(1/4)
        let near = (rem / tc).sqrt().sqrt();
        (c.a * rem_m375, phase, near, c.merge)
    } else {
        (GW_MERGE, c.phase_merge + GW_MERGE * (t - c.merge), c.far, c.merge)
    }
}

/// The sounding voices of SCHWINGUNG's scene `scene` at `t` seconds into
/// it, for a scene `len` seconds long (past `len` they carry on, for the
/// score's cross-fade). See the table above for what each means.
pub fn voices(scene: usize, t: f32, len: f32) -> [Voice; VOICES] {
    let (t, len) = (f64::from(t).max(0.0), f64::from(len).max(BAR));
    let mut v = [Voice::default(); VOICES];
    let mut put = |i: usize, x: Voice| {
        if let Some(slot) = v.get_mut(i) {
            *slot = x;
        }
    };
    let enter = smooth(t / 1.5);
    match scene {
        0 => {
            let (f, p) = line(&bars(TITLE.map(|(a, b)| A3 * a / b + DRIFT)), 0.15, t);
            put(0, voice(A3, 0.55 * enter, A3 * t, 0.0));
            put(1, voice(f, 0.55 * enter, p, 0.0));
        }
        1 => {
            put(0, voice(PENDULUM, 0.35, PENDULUM * t, 0.0));
            put(1, voice(FOUCAULT, 0.25, FOUCAULT * t, FOUCAULT_TURN * t));
        }
        2 => {
            let struck = FORK_STRIKES.iter().copied().filter(|s| *s <= t).fold(0.0, f64::max);
            put(0, voice(FORK, 0.8 * (-(t - struck) / FORK_DECAY).exp(), FORK * t, 0.0));
        }
        3 => {
            let (f, p) = line(&bars(CHLADNI_TUNE.map(chladni)), 0.04, t);
            let (k, tau) = chladni_note(t);
            put(0, voice(f, 1.0 - (-tau / 0.5).exp(), p, k as f64));
        }
        4 => {
            let h = (t / 4.0).floor().clamp(0.0, 4.0) + 1.0;
            let (f, p) = line(&[(0.0, PIPE), (4.0, 2.0 * PIPE), (8.0, 3.0 * PIPE), (12.0, 4.0 * PIPE), (16.0, 5.0 * PIPE)], 0.03, t);
            put(0, voice(PIPE, 0.6 * enter, PIPE * t, h));
            put(1, voice(f, 0.6 * enter, p, h));
        }
        5 => {
            let mut roots = [(0.0, 0.0); 5];
            for (i, (r, f)) in roots.iter_mut().zip(FOURIER_ROOTS).enumerate() {
                *r = (i as f64 * FOURIER_STEP, f);
            }
            let (f, p) = line(&roots, 0.08, t);
            for i in 0..VOICES {
                let k = (2 * i + 1) as f64;
                put(i, voice(k * f, 0.6 / k * smooth(t - FOURIER_STEP * i as f64), k * p, k));
            }
        }
        6 => {
            // An exponential sweep from an octave below to an octave above.
            let x = t / len;
            let ratio = (2.0 * x - 1.0).exp2();
            let drive = RESONANCE * ratio;
            let phase = RESONANCE * len / (2.0 * std::f64::consts::LN_2) * (ratio - 0.5);
            let r = drive / RESONANCE;
            let swing = (1.0 / QUALITY) / ((1.0 - r * r).powi(2) + (r / QUALITY).powi(2)).sqrt();
            put(0, voice(drive, swing.min(1.0) * enter, phase, RESONANCE / drive));
        }
        7 => {
            let (f, p) = line(&bars(LC_TUNE), LC_GLIDE, t);
            let (_, tau) = bar(t, LC_TUNE.len() - 1);
            let energy = 0.75 * (0.6 + 0.4 * (-tau / 0.8).exp()) * enter;
            put(0, voice(f, energy, p, (A3 / f).powi(2)));
        }
        8 => {
            let (rate, sparks) = line(&SPARKS, 0.0, t);
            let (f, p) = line(&bars(RADIO_TUNE), 0.0, t);
            let since = sparks.fract() / rate;
            put(0, voice(rate, 0.8, sparks, 0.0));
            put(1, voice(f, 0.8 * (-since / SPARK_RING).exp(), p, 0.0));
        }
        9 => {
            let mut modes = [(0.0, 0.0); 10];
            for (i, m) in modes.iter_mut().enumerate() {
                *m = (i as f64 * BAR, CAVITY * f64::from(CAVITY_FIRST + i as u32));
            }
            let (f, p) = line(&modes, 0.02, t);
            let (_, tau) = bar(t, modes.len() - 1);
            let build = smooth(t / 3.0) * (1.0 - 0.6 * (-tau / 0.25).exp());
            put(0, voice(f, build, p, (f / CAVITY).round()));
        }
        10 => {
            let mut lines = [(0.0, 0.0); 12];
            for (i, l) in lines.iter_mut().enumerate() {
                let n = |j: usize| ATOM.get(j).map_or(1, |s| s.0);
                *l = (i as f64 * BAR, photon(n(i), n(i + 1)));
            }
            let (f, p) = line(&lines, 0.0, t);
            let (from, to, tau) = atom_jump(t);
            let code = |(n, l, m): (u32, u32, u32)| f64::from(n * 100 + l * 10 + m);
            put(0, voice(0.0, 1.0, 0.0, code(from)));
            put(1, voice(f, smooth((tau - JUMP_AT) / JUMP_TAKES), p, code(to)));
        }
        11 => {
            let (f, p, near, merge) = chirp(t);
            let far = CHIRP.far;
            let amp = if t < merge { 0.9 * (far / near) } else { 0.9 * (-(t - merge) / GW_RING).exp() };
            put(0, voice(f, amp * enter.max(0.3), p, ((near - far) / (1.0 - far)).max(0.0)));
        }
        _ => {}
    }
    v
}

/// The score: each shot's voices synthesised with their own timbre, a
/// quiet accompaniment under them, a room, and a cross-fade at every cut.
/// `shots` are each shot's bars and set name.
pub fn play(out: &synth::play::Out, bpm: f32, shots: Vec<(u32, String)>) -> Box<dyn std::any::Any> {
    Box::new(out.music(score::Score::new(bpm, &shots)))
}

/// The scene number of a set name ("schwing.chladni"), if it is SCHWINGUNG's.
pub fn scene_of(set: &str) -> Option<usize> {
    let name = set.strip_prefix("schwing.")?;
    crate::sets::schwing::NAMES.iter().position(|n| *n == name)
}
