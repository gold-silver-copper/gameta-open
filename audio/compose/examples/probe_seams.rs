//! 10-song OLD-vs-NEW review probe for `feral/seams-engine`:
//! measures whole-song loudness, Loud->Quiet/Still seam tails, drop first-beat
//! lift, and bar-1 / lone-section swells.

use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::score::Role;
use compose::vau;

const RATE_F: f32 = RATE as f32;

fn rms_db(audio: &[f32], bpm: f64, a: f64, b: f64) -> f64 {
    let n = audio.len() / 2;
    let i = frame(a, bpm, RATE_F).min(n);
    let j = frame(b, bpm, RATE_F).min(n).max(i);
    let slice = &audio[2 * i..2 * j];
    if slice.is_empty() {
        return -120.0;
    }
    let sum: f64 = slice.iter().map(|&v| f64::from(v).powi(2)).sum();
    10.0 * (sum / slice.len() as f64 + 1e-12).log10()
}

fn peak_db(audio: &[f32], bpm: f64, a: f64, b: f64) -> f64 {
    let n = audio.len() / 2;
    let i = frame(a, bpm, RATE_F).min(n);
    let j = frame(b, bpm, RATE_F).min(n).max(i);
    let pk = audio[2 * i..2 * j]
        .iter()
        .map(|v| v.abs())
        .fold(0.0f32, f32::max);
    20.0 * f64::from(pk).max(1e-6).log10()
}

fn measure_song(label: &str, song: &vau::play::Song) {
    let (sc, _) = vau::play::score(song).expect("score");
    let audio = render(&sc, 0.0).expect("render");
    let bpm = sc.chart.bpm.get();
    let lufs = f64::from(dsp::measure::loudness(&audio, RATE_F));
    let nf = audio.iter().filter(|x| !x.is_finite()).count();
    println!("SONG {label} bpm={bpm:.0} lufs={lufs:.3} nf={nf}");

    let secs = &sc.chart.sections;
    // Bar-1 swell check if section 0 is Lift/Open
    if let Some(s0) = secs.first() {
        let a = s0.span.from().to_f64();
        let b = s0.span.to().to_f64();
        if b - a >= 2.0 {
            let early = rms_db(&audio, bpm, a, a + 0.5);
            let late = rms_db(&audio, bpm, b - 0.5, b);
            println!(
                "  BAR1 {label} role={:?} span={a:.1}-{b:.1} early={early:.2} late={late:.2} swell={:+.2}",
                s0.role,
                late - early
            );
        }
    }

    for w in secs.windows(2) {
        let (prev, next) = (&w[0], &w[1]);
        let line = next.span.from().to_f64();
        let p_end = rms_db(&audio, bpm, (line - 0.25).max(0.0), line);
        let n_b1 = rms_db(&audio, bpm, line, line + 0.25);
        let n_b2 = rms_db(&audio, bpm, line + 0.25, line + 0.50);
        let n_pk = peak_db(&audio, bpm, line, line + 0.25);
        // Drop: entering Hard from non-Hard
        if prev.role != Role::Hard && next.role == Role::Hard {
            let prev_body = rms_db(&audio, bpm, (line - 1.0).max(0.0), line);
            let drop_body = rms_db(&audio, bpm, line, (line + 1.0).min(next.span.to().to_f64()));
            println!(
                "  DROP {label} @{line:.1} {:?}->{:?} b1={n_b1:.2} pk={n_pk:.2} lift_b1={:+.2} lift_bar={:+.2}",
                prev.role,
                next.role,
                n_b1 - prev_body,
                drop_body - prev_body
            );
        }
        // Tail: leaving Hard into Quiet/Open/Lift (or high energy -> lower energy)
        if prev.role == Role::Hard && next.role != Role::Hard {
            let t0 = rms_db(&audio, bpm, line, line + 0.0625);
            let t1 = rms_db(&audio, bpm, line + 0.0625, line + 0.125);
            let t2 = rms_db(&audio, bpm, line + 0.125, line + 0.25);
            println!(
                "  TAIL {label} @{line:.1} {:?}->{:?} pre={p_end:.2} t0={t0:.2} t1={t1:.2} t2={t2:.2} b2={n_b2:.2}",
                prev.role, next.role
            );
        }
    }
}

fn main() {
    let cases = [
        ("thall", "deathcore", 93046),
        ("thall", "void", 93042),
        ("thall", "melodeath", 93051),
        ("dubstep", "brostep", 93042),
        ("dubstep", "colorbass", 93042),
        ("trap", "atlanta", 93042),
        ("trap", "rage", 93042),
        ("witch house", "drag", 93042),
        ("witch house", "chapel", 93042),
        ("black metal", "raw", 93042),
    ];
    for (genre, style, seed) in cases {
        let page = vau::page_as(genre, style, seed).expect("page_as");
        let song = vau::song("page", &page, vau::shelf).expect("song");
        measure_song(&format!("{style}-{seed}"), &song);
    }

    // Synthetic check 1: bar-1 swell (section 0 is rise 0..4, then full 4..8)
    let bar1_swell = "(song bar1 (bpm 120) (key d minor) (seed 7)
  (players (lead cello) (drums tight-kit))
  (section 4 rise (lead (loop (tune (1 4)))))
  (section 4 full (lead (loop (tune (1 4)))) (drums (loop (grid (kick \"X-------X-------\"))))))";
    let s1 = vau::song("bar1", bar1_swell, vau::shelf).expect("bar1");
    measure_song("SYNTH_BAR1_SWELL", &s1);

    // Synthetic check 2: player ONLY plays in section 1 (rise 4..8) — checks enters.len()==1 with first>0
    let lone_rise = "(song lone (bpm 120) (key d minor) (seed 7)
  (players (lead cello) (drums tight-kit))
  (section 4 open (drums (loop (grid (hats \"x-x-x-x-x-x-x-x-\")))))
  (section 4 rise (lead (loop (tune (1 4)))) (drums (loop (grid (hats \"x-x-x-x-x-x-x-x-\")))))
  (section 4 full (drums (loop (grid (kick \"X-------X-------\"))))))";
    let s2 = vau::song("lone", lone_rise, vau::shelf).expect("lone");
    let (sc2, _) = vau::play::score(&s2).expect("score lone");
    let audio2 = render(&sc2, 0.0).expect("render lone");
    let r_start = rms_db(&audio2, 120.0, 4.0, 4.5);
    let r_end = rms_db(&audio2, 120.0, 7.5, 8.0);
    println!(
        "SYNTH_LONE_RISE bar4={r_start:.2} bar7.5={r_end:.2} swell={:+.2}",
        r_end - r_start
    );
}
