//! Piece-by-piece acoustic drum/cymbal gap probe and equal-loudness clip renderer.

use compose::pattern::lower::{RATE, lower};
use compose::pattern::measure::frame;
use compose::vau;
use dsp::Part as _;
use std::fs::File;
use std::io::Write;
use std::time::Instant;
use synth::fx::desk::{Desk, Space, Track};
use synth::instruments::node::catalogue;
use synth::instruments::node::kit::{self, Drum, Kit, Stroke};
use synth::instruments::storm::{Hit, Kit as StormKit, TOMS};
use synth::mixer::{Config, Host, Render};
use synth::song::{
    Beat, Curve, EngineFrame, Note, NoteId, Song, SongBuilder, SongFrame, Tempo, TempoMap,
};

const RATE_F: f32 = RATE as f32;
const BLOCK_FRAMES: usize = 256;

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-20).log10()
}

fn amp_db(x: f64) -> f64 {
    20.0 * x.max(1e-10).log10()
}

fn spec_bands_cent_f0(mono: &[f32], n_fft: usize) -> ([f64; 6], f64, f64) {
    let mut padded;
    let src = if mono.len() < n_fft {
        padded = vec![0.0f32; n_fft];
        padded[..mono.len()].copy_from_slice(mono);
        &padded[..]
    } else {
        mono
    };
    let bin_hz = f64::from(RATE_F) / n_fft as f64;
    let mut bands = [0.0f64; 6];
    let mut tot = 0.0f64;
    let mut cent_num = 0.0f64;
    let mut avg = vec![0.0f64; n_fft / 2 + 1];
    dsp::measure::spectra(src, n_fft, n_fft / 2, |bins| {
        for (k, &p) in bins.iter().enumerate().skip(1) {
            let pf = f64::from(p);
            let hz = k as f64 * bin_hz;
            avg[k] += pf;
            tot += pf;
            cent_num += hz * pf;
            let idx = if hz < 60.0 {
                0
            } else if hz < 120.0 {
                1
            } else if hz < 400.0 {
                2
            } else if hz < 2000.0 {
                3
            } else if hz < 6000.0 {
                4
            } else {
                5
            };
            bands[idx] += pf;
        }
    });
    for b in &mut bands {
        *b = 100.0 * *b / tot.max(1e-30);
    }
    let cent = cent_num / tot.max(1e-30);
    let k0 = (30.0 / bin_hz).ceil().max(1.0) as usize;
    let k1 = ((450.0 / bin_hz) as usize).min(avg.len());
    let f0_k = (k0..k1)
        .max_by(|&a, &b| avg[a].total_cmp(&avg[b]))
        .unwrap_or(k0);
    (bands, cent, f0_k as f64 * bin_hz)
}

fn decay_ms(x: &[f32]) -> (f64, f64, f64) {
    let pk = x.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    if pk < 1e-6 {
        return (0.0, 0.0, 0.0);
    }
    let i10 = x.iter().position(|v| v.abs() >= 0.1 * pk).unwrap_or(0);
    let i90 = x.iter().position(|v| v.abs() >= 0.9 * pk).unwrap_or(i10);
    let atk = (i90.saturating_sub(i10)) as f64 * 1000.0 / f64::from(RATE_F);

    let hop = (RATE as usize) / 100; // 10ms
    let env: Vec<f64> = x
        .chunks_exact(hop)
        .map(|c| (c.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / hop as f64 + 1e-30).sqrt())
        .collect();
    let (imax, emax) = env
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 1e-12));
    let find = |ratio: f64| -> f64 {
        let thr = emax * ratio;
        for j in (imax..env.len()).rev() {
            if env[j] >= thr {
                return (j - imax) as f64 * 10.0;
            }
        }
        0.0
    };
    (atk, find(0.1), find(0.01))
}

fn hp_filter(x: &[f32], fc: f32) -> Vec<f32> {
    let mut hp = dsp::Biquad::highpass(RATE_F, fc, 0.707);
    x.iter().map(|&v| hp.run(v)).collect()
}

fn lp_filter(x: &[f32], fc: f32) -> Vec<f32> {
    let mut lp = dsp::Biquad::lowpass(RATE_F, fc, 0.707);
    x.iter().map(|&v| lp.run(v)).collect()
}

fn pair_corr(a: &[f32], b: &[f32], max_lag: usize) -> f64 {
    let n = a.len().min(b.len());
    if n < 64 {
        return 0.0;
    }
    let mut best = -1.0f64;
    for lag in -(max_lag as isize)..=(max_lag as isize) {
        let (u, v) = if lag >= 0 {
            (&a[lag as usize..n], &b[..n - lag as usize])
        } else {
            let k = (-lag) as usize;
            (&a[..n - k], &b[k..n])
        };
        let mut dot = 0.0f64;
        let mut nu = 0.0f64;
        let mut nv = 0.0f64;
        for (&p, &q) in u.iter().zip(v) {
            let (pf, qf) = (f64::from(p), f64::from(q));
            dot += pf * qf;
            nu += pf * pf;
            nv += qf * qf;
        }
        if nu > 1e-18 && nv > 1e-18 {
            best = best.max(dot / (nu.sqrt() * nv.sqrt()));
        }
    }
    best
}

fn render_hit(kit: &mut StormKit, hit: Hit, vel: f32, secs: f32) -> Vec<f32> {
    kit.hit(hit, vel, 0, 1.0);
    let n = (secs * RATE_F) as usize;
    let mut mono = Vec::with_capacity(n);
    for _ in 0..n {
        let (l, r) = kit.run();
        mono.push(0.5 * (l + r));
    }
    mono
}

fn profile_kit(name: &str, make: impl Fn(u32) -> StormKit) {
    let [high, mid, floor] = TOMS;
    let pieces = [
        ("Kick", Hit::Kick, 1.2f32),
        ("Snare", Hit::Snare, 1.2),
        ("Ghost", Hit::Ghost, 0.8),
        ("HighTom", Hit::Tom(high), 1.8),
        ("MidTom", Hit::Tom(mid), 1.8),
        ("FloorTom", Hit::Tom(floor), 2.2),
        ("Hat", Hit::Hat, 0.6),
        ("OpenHat", Hit::OpenHat, 2.0),
        ("Ride", Hit::Ride, 2.5),
        ("Crash", Hit::Crash, 2.5),
        ("China", Hit::China, 2.0),
    ];
    println!("\n==================== KIT: {name} ====================");
    for (pname, hit, secs) in pieces {
        println!("\n--- {name} :: {pname} ---");
        for (vlabel, vel) in [("soft", 0.25f32), ("mid ", 0.60), ("hard", 1.00)] {
            let mut k = make(42);
            let x = render_hit(&mut k, hit, vel, secs);
            let n500 = ((0.5 * RATE_F) as usize).min(x.len());
            let rms =
                (x[..n500].iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / n500 as f64).sqrt();
            let pk = f64::from(x.iter().map(|v| v.abs()).fold(0.0f32, f32::max));
            let (atk, t20, t40) = decay_ms(&x);
            let n25 = ((0.025 * RATE_F) as usize).min(x.len());
            let (_, atk_cent, _) = spec_bands_cent_f0(&x[..n25], 1024);
            let n350 = ((0.35 * RATE_F) as usize).min(x.len());
            let (bands, cent, f0) = spec_bands_cent_f0(&x[..n350], 4096);
            println!(
                "  {vlabel} (v={vel:.2}): rms={:5.1}dB cr={:4.1} atk={:4.1}ms T20={:4.0}ms T40={:4.0}ms f0={:5.1}Hz cent={:5.0}Hz (atkC={:5.0}Hz) | <60={:4.1} 60-120={:4.1} 120-400={:4.1} 400-2k={:4.1} 2-6k={:4.1} >6k={:4.1}",
                amp_db(rms),
                amp_db(pk / rms.max(1e-12)),
                atk,
                t20,
                t40,
                f0,
                cent,
                atk_cent,
                bands[0],
                bands[1],
                bands[2],
                bands[3],
                bands[4],
                bands[5]
            );
        }
        // 6-repeat life at vel 0.85
        let mut k = make(99);
        let mut strokes: Vec<Vec<f32>> = Vec::new();
        let mut lvls = Vec::new();
        let mut cents = Vec::new();
        let win = (0.25 * RATE_F) as usize;
        for _ in 0..6 {
            let x = render_hit(&mut k, hit, 0.85, 0.45);
            let seg = x[..win.min(x.len())].to_vec();
            let rms =
                (seg.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / seg.len() as f64).sqrt();
            let (_, c, _) = spec_bands_cent_f0(&seg, 4096);
            lvls.push(amp_db(rms));
            cents.push(c);
            strokes.push(seg);
        }
        let mut r_all = Vec::new();
        let mut r_lo = Vec::new();
        let mut r_hi = Vec::new();
        let los: Vec<Vec<f32>> = strokes.iter().map(|s| lp_filter(s, 150.0)).collect();
        let his: Vec<Vec<f32>> = strokes.iter().map(|s| hp_filter(s, 400.0)).collect();
        let lag = (0.004 * RATE_F) as usize;
        for i in 0..strokes.len() {
            for j in (i + 1)..strokes.len() {
                r_all.push(pair_corr(&strokes[i], &strokes[j], lag));
                r_lo.push(pair_corr(&los[i], &los[j], lag));
                r_hi.push(pair_corr(&his[i], &his[j], lag));
            }
        }
        let sd = |v: &[f64]| -> f64 {
            let m = v.iter().sum::<f64>() / v.len() as f64;
            (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
        };
        let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        println!(
            "  LIFE (6x v=0.85): lvlSD={:.2}dB centSD={:.0}Hz corr_all={:.3} corr_<150={:.3} corr_>400={:.3}",
            sd(&lvls),
            sd(&cents),
            avg(&r_all),
            avg(&r_lo),
            avg(&r_hi),
        );
    }
}

fn render_song_timed(song: &Song, frames: usize) -> (Vec<f32>, f64) {
    let ch = usize::from(song.channels()).max(2);
    let cfg = Config {
        rate: song.rate(),
        channels: ch as u16,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&cfg).expect("host");
    host.seek_at(song, EngineFrame(0), SongFrame(0))
        .expect("seek");
    let mut r = Render::new(engine);
    let mut out = Vec::with_capacity(frames * 2);
    let mut block = vec![0.0f32; BLOCK_FRAMES * ch];
    let mut times = Vec::new();
    let mut done = 0;
    while done < frames {
        let take = (frames - done).min(BLOCK_FRAMES);
        let slice = &mut block[..take * ch];
        let t0 = Instant::now();
        r.pull(slice, ch);
        let us = t0.elapsed().as_secs_f64() * 1e6;
        if take == BLOCK_FRAMES {
            times.push(us);
        }
        for f in slice.chunks_exact(ch) {
            out.push(f[0]);
            out.push(f[1]);
        }
        done += take;
    }
    times.sort_by(f64::total_cmp);
    let p99 = times[((times.len() - 1) as f64 * 0.99).round() as usize];
    (out, p99)
}

fn write_wav_equal_lufs(path: &str, stereo: &[f32], target_lufs: f64) -> (f64, f64) {
    let raw_lufs = f64::from(dsp::measure::loudness(stereo, RATE_F));
    let gain = if raw_lufs.is_finite() {
        10.0f64.powf((target_lufs - raw_lufs) / 20.0)
    } else {
        1.0
    };
    let raw_pk = f64::from(dsp::measure::true_peak(stereo)).max(1e-9);
    let g = gain.min(10.0f64.powf(-1.0 / 20.0) / raw_pk) as f32;
    let scaled: Vec<f32> = stereo.iter().map(|&x| (x * g).clamp(-1.0, 1.0)).collect();
    let out_lufs = f64::from(dsp::measure::loudness(&scaled, RATE_F));
    let mut f = File::create(path).expect("wav");
    let n = scaled.len() as u32;
    let bytes = n * 2;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + bytes).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&RATE.to_le_bytes()).unwrap();
    f.write_all(&(RATE * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&bytes.to_le_bytes()).unwrap();
    for &x in &scaled {
        let s = (x * 32767.0).round() as i16;
        f.write_all(&s.to_le_bytes()).unwrap();
    }
    (raw_lufs, out_lufs)
}

fn check_vau_kit(name: &str, wav_name: &str) {
    let src = format!(
        r#"(phrase p1 (grid
  (kick  "X-----x---X-----")
  (snare "----X-------X---")
  (ghost "--x---x---x---x-")
  (hats  "x-x-x-x-x-x-o-x-")
  (crash "X---------------")))
(phrase p2 (grid
  (kick  "X---X-----X-X---")
  (snare "----X-------X---")
  (ride  "x-x-x-x-x-x-x-x-")
  (tom1  "----------X-----")
  (tom2  "------------X---")
  (tom3  "--------------X-")
  (china "--------X-------")))
(song probe (bpm 118) (key d minor) (seed 7)
  (players (drums {name} (level 0)))
  (section 4 full (drums (loop p1)))
  (section 4 full (drums (loop p2))))"#
    );
    let parsed = vau::song("probe", &src, vau::shelf).expect("vau song");
    let (score, _) = vau::play::score(&parsed).expect("score");
    let song = lower(&score).expect("lower");
    let frames = (frame(score.chart.end.to_f64(), score.chart.bpm.get(), RATE_F) + RATE as usize)
        .min(RATE as usize * 20);
    let late = song.latency() as usize;
    let (all, p99) = render_song_timed(&song, frames + late);
    let audio = all.get(late * 2..).unwrap_or(&[]).to_vec();
    let (raw, out) = write_wav_equal_lufs(wav_name, &audio, -18.0);
    let pk = amp_db(f64::from(dsp::measure::true_peak(&audio)));
    let nf = audio.iter().filter(|x| !x.is_finite()).count();
    let sm = {
        let mut lp_m = dsp::Biquad::lowpass(RATE_F, 120.0, 0.707);
        let mut lp_s = dsp::Biquad::lowpass(RATE_F, 120.0, 0.707);
        let (mut pm, mut ps) = (0.0f64, 0.0f64);
        for c in audio.chunks_exact(2) {
            let m = lp_m.run(0.5 * (c[0] + c[1]));
            let s = lp_s.run(0.5 * (c[0] - c[1]));
            pm += f64::from(m) * f64::from(m);
            ps += f64::from(s) * f64::from(s);
        }
        db(ps / pm.max(1e-20))
    };
    println!(
        "\nVAU CLIP {name}: raw_LUFS={raw:.2} out_LUFS={out:.2} peak={pk:.2}dBTP S/M<120={sm:.1}dB p99={p99:.1}us non_finite={nf} wav={wav_name}"
    );
}

fn check_tour(name: &str) {
    let entries = catalogue::catalogue();
    let Some(e) = entries.iter().find(|e| e.name() == name) else {
        println!("TOUR {name}: not in catalogue");
        return;
    };
    let beat = Tempo::hold(120_000).unwrap();
    let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, beat)]).unwrap();
    let mut s = SongBuilder::new(map);
    let mut desk = Desk::new(&mut s, Space::default());
    e.tour(&mut s, &mut desk, 0).expect("tour");
    let song = s.build().expect("build");
    let frames = (6 * RATE) as usize;
    let (audio, p99) = render_song_timed(&song, frames);
    let lufs2 = f64::from(dsp::measure::loudness(
        &audio[..(2 * RATE as usize * 2).min(audio.len())],
        RATE_F,
    ));
    let lufs6 = f64::from(dsp::measure::loudness(&audio, RATE_F));
    let authored = e.level().unwrap_or(0.0);
    let sug = f64::from(authored) - (lufs2 + 20.0);
    println!(
        "TOUR {name:12}: authored={authored:+5.1}dB  tour2s={lufs2:6.2} (sug={sug:+5.1}dB)  tour6s={lufs6:6.2}  p99={p99:.1}us"
    );
}

fn kick_peak(name: &str, mut k: StormKit) {
    let x = render_hit(&mut k, Hit::Kick, 1.0, 0.5);
    let pk = x.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    println!("KICK_FULL {name:12}: peak={pk:.3}");
}

fn render_expressive_showcase(wav_name: &str) {
    // Showcase Kit::PLACE (snare center -> rim), Kit::PEDAL (continuous closed -> open -> closed hat),
    // and Kit::CHOKE (ringing crash grabbed mid-tail).
    let beat = Tempo::hold(120_000).unwrap();
    let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, beat)]).unwrap();
    let mut s = SongBuilder::new(map);
    let desk = Desk::new(&mut s, Space::default());
    let k = s.add(Kit::new(kit::STAGE));
    let _strips = kit::mixed(&desk, &mut s, k, |_| Track::PLAIN);
    let mut id = 1u32;
    // Bar 1-2 (beats 0..8): 8 snare strokes sweeping PLACE +0.95 (center) -> -0.95 (rimshot)
    for i in 0..8 {
        let strike = 0.95 - 1.90 * (i as f32 / 7.0);
        let at = Beat::parts::<2>(i);
        s.note(
            k,
            Note::new(at, Beat::parts::<2>(1), Stroke::of(Drum::Snare))
                .id(NoteId(id))
                .velocity(0.9)
                .curve(Kit::PLACE, Curve::constant(strike)),
        );
        id += 1;
    }
    // Bar 3-4 (beats 8..16): 16 eighth-note hats with continuous PEDAL sweeping 0 -> 1 -> 0
    s.bind(
        k,
        Kit::PEDAL,
        Curve::new([
            (Beat::ZERO, -1.0),
            (Beat::whole(8), 0.0),
            (Beat::whole(12), 1.0),
            (Beat::whole(15), 0.0),
        ]),
    );
    for i in 0..16 {
        let at = Beat::parts::<2>(16 + i);
        s.note(
            k,
            Note::new(at, Beat::parts::<4>(1), Stroke::of(Drum::Hat))
                .id(NoteId(id))
                .velocity(0.85),
        );
        id += 1;
    }
    // Bar 5 (beats 16..20): free crash vs choked crash (Kit::CHOKE jumps to 1.0 after 1 beat)
    s.note(
        k,
        Note::new(Beat::whole(16), Beat::whole(2), Stroke::of(Drum::Crash))
            .id(NoteId(id))
            .velocity(0.95),
    );
    id += 1;
    s.note(
        k,
        Note::new(Beat::whole(18), Beat::whole(2), Stroke::of(Drum::Crash))
            .id(NoteId(id))
            .velocity(0.95)
            .curve(
                Kit::CHOKE,
                Curve::new([(Beat::ZERO, 0.0), (Beat::parts::<2>(1), 1.0)]),
            ),
    );
    let song = s.build().expect("expressive song");
    let frames = (11 * RATE) as usize;
    let (audio, p99) = render_song_timed(&song, frames);
    let (raw, out) = write_wav_equal_lufs(wav_name, &audio, -18.0);
    println!(
        "EXPRESSIVE SHOWCASE: raw_LUFS={raw:.2} out_LUFS={out:.2} p99={p99:.1}us wav={wav_name}"
    );
}

fn main() {
    profile_kit("stage (kit)", |seed| StormKit::new(RATE_F, seed));
    profile_kit("tight (tight-kit)", |seed| StormKit::tight(RATE_F, seed));
    profile_kit("metal (metal-kit)", |seed| StormKit::metal(RATE_F, seed));
    profile_kit("garage (garage-kit)", |seed| StormKit::garage(RATE_F, seed));
    profile_kit("studio (studio-kit)", |seed| StormKit::studio(RATE_F, seed));

    println!("\n=== KICK FULL PEAKS (for kitbody.rs) ===");
    kick_peak("STAGE_FULL", StormKit::new(RATE_F, 0x0D_EAD));
    kick_peak("TIGHT_FULL", StormKit::tight(RATE_F, 0x0D_EAD));
    kick_peak("METAL_FULL", StormKit::metal(RATE_F, 0x0D_EAD));
    kick_peak("GARAGE_FULL", StormKit::garage(RATE_F, 0x0D_EAD));
    kick_peak("STUDIO_FULL", StormKit::studio(RATE_F, 0x0D_EAD));

    println!("\n=== MACHINE DETERMINISM ===");
    for (name, mk) in [
        ("tr808", StormKit::tr808 as fn(f32, u32) -> StormKit),
        ("tr909", StormKit::tr909 as fn(f32, u32) -> StormKit),
        ("dull_hat", StormKit::dull_hat as fn(f32, u32) -> StormKit),
    ] {
        let mut k = mk(RATE_F, 77);
        let mut hats = Vec::new();
        let mut kicks = Vec::new();
        for _ in 0..4 {
            hats.push(render_hit(&mut k, Hit::Hat, 0.85, 0.25));
            kicks.push(render_hit(&mut k, Hit::Kick, 0.85, 0.45));
        }
        let rh = pair_corr(&hats[0], &hats[1], 16);
        let rk = pair_corr(&kicks[0], &kicks[1], 16);
        println!("MACHINE {name:10}: kick corr_r={rk:.4}  hat corr_r={rh:.4}");
    }
    println!("\n=== CATALOGUE TOURS ===");
    for n in [
        "kit",
        "tight kit",
        "metal kit",
        "garage kit",
        "studio kit",
        "808",
        "909",
        "low clap",
        "dull hat",
    ] {
        check_tour(n);
    }
    check_vau_kit("kit", "after_kit.wav");
    check_vau_kit("tight-kit", "after_tight_kit.wav");
    check_vau_kit("metal-kit", "after_metal_kit.wav");
    check_vau_kit("garage-kit", "after_garage_kit.wav");
    check_vau_kit("studio-kit", "after_studio_kit.wav");
    render_expressive_showcase("after_params_expressive.wav");
}
