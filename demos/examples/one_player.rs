//! Scratch, never joined: the demos' sheets as they are now. `list PIECE..` a number and
//! the loudness of each seat, `jump PIECE..`.
use engine::Demo;
use engine::music::{SR, Score, length, render_sheet};
use std::time::Instant;
use synth::mixer::{Config, Host, Render};
use synth::sheet::{Player, Sheet, Sound};
use synth::song::{EngineFrame, Q, Song, SongFrame};

fn pieces() -> Vec<(&'static str, &'static dyn Score)> {
    vec![
        ("abyss", <demos::abyss::Abyss as Demo>::SCORE),
        ("ephemeris", <demos::ephemeris::Ephemeris as Demo>::SCORE),
        ("mapdemo", <demos::mapdemo::Meridian as Demo>::SCORE),
        ("metropolis", <demos::metropolis::Metropolis as Demo>::SCORE),
        ("voyagers", <demos::voyagers::Voyagers as Demo>::SCORE),
        ("deeptime", <demos::deeptime::DeepTime as Demo>::SCORE),
        ("inside", <demos::inside::Inside as Demo>::SCORE),
        ("journey", <demos::journey::Journey as Demo>::SCORE),
        ("live", <demos::live::Live as Demo>::SCORE),
        ("signal", <demos::signal::Signal as Demo>::SCORE),
        ("watershed", <demos::watershed::Watershed as Demo>::SCORE),
        ("weather", <demos::weather::Weather as Demo>::SCORE),
        ("pysanka", <culture::pysanka::Pysanka as Demo>::SCORE),
        ("rushnyk", <culture::rushnyk::Rushnyk as Demo>::SCORE),
        ("tserkva", <culture::tserkva::Tserkva as Demo>::SCORE),
        ("futhark", <culture::futhark::Futhark as Demo>::SCORE),
        ("galdr", <culture::galdr::Galdr as Demo>::SCORE),
        ("sri-yantra", <culture::sanskrit::SriYantra as Demo>::SCORE),
        ("akshara", <culture::sanskrit::Akshara as Demo>::SCORE),
        ("nakshatra", <culture::sanskrit::Nakshatra as Demo>::SCORE),
        ("lapidaria", <culture::latin::Lapidaria as Demo>::SCORE),
        ("tessera", <culture::latin::Tessera as Demo>::SCORE),
        ("oculus", <culture::latin::Oculus as Demo>::SCORE),
        ("meander", <culture::greek::Meander as Demo>::SCORE),
        ("antikythera", <culture::greek::Antikythera as Demo>::SCORE),
        ("parthenon", <culture::greek::Parthenon as Demo>::SCORE),
        ("cuneiform", <culture::sumerian::Cuneiform as Demo>::SCORE),
        ("ziggurat", <culture::sumerian::Ziggurat as Demo>::SCORE),
        ("uruk-seal", <culture::sumerian::UrukSeal as Demo>::SCORE),
        ("stele", <culture::akkadian::Stele as Demo>::SCORE),
        ("ishtar", <culture::akkadian::Ishtar as Demo>::SCORE),
        ("mulapin", <culture::akkadian::MulApin as Demo>::SCORE),
        ("cartouche", <culture::egyptian::Cartouche as Demo>::SCORE),
        ("karnak", <culture::egyptian::Karnak as Demo>::SCORE),
        ("duat", <culture::egyptian::Duat as Demo>::SCORE),
        ("knotwork", <culture::celtic::Knotwork as Demo>::SCORE),
        ("ogham", <culture::celtic::Ogham as Demo>::SCORE),
        ("newgrange", <culture::celtic::Newgrange as Demo>::SCORE),
        ("shanshui", <culture::chinese::ShanShui as Demo>::SCORE),
        ("oracle", <culture::chinese::Oracle as Demo>::SCORE),
        ("dougong", <culture::chinese::Dougong as Demo>::SCORE),
        ("kintsugi", <culture::japanese::Kintsugi as Demo>::SCORE),
        ("kumiko", <culture::japanese::Kumiko as Demo>::SCORE),
        ("ukiyo", <culture::japanese::Ukiyo as Demo>::SCORE),
        ("petroglyph", <culture::native::Petroglyph as Demo>::SCORE),
        ("wampum", <culture::native::Wampum as Demo>::SCORE),
        ("formline", <culture::native::Formline as Demo>::SCORE),
        ("solstice", <culture::solstice::Solstice as Demo>::SCORE),
    ]
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| f64::from(v * v)).sum::<f64>() / x.len().max(1) as f64).sqrt() as f32
}

fn print(p: &Player) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |s: String| {
        for b in s.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    let send = |x: Option<f32>| x.map_or("-".into(), |x| format!("{x:.1}"));
    eat(format!(
        "{} {:.2} {} {}",
        p.row,
        p.pan,
        send(p.room),
        send(p.echo)
    ));
    let mut notes = p.notes.clone();
    notes.sort_by_key(|n| n.at);
    for n in &notes {
        let said = match n.sound {
            Sound::Pitch(p) => format!("{p:.2}"),
            Sound::Stroke(w) => w.to_string(),
        };
        eat(format!("{} {} {said} {:.3}", n.at, n.len.max(1), n.loud));
    }
    h
}

fn list(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let sheet = score.sheet();
    sheet.song(SR as u32)?;
    println!("== {name}: {} players", sheet.players.len());
    let beat = length(score) / 3.0 * f64::from(sheet.bpm) / 60.0;
    for p in &sheet.players {
        let mut alone = sheet.only(p.id);
        for p in &mut alone.players {
            p.ride.clear();
        }
        let x = db(rms(&render_sheet(&alone, beat, 60.0)));
        println!(
            "   {:<14} {:<14} {:>5} notes {x:7.1} dB | {:016x} at {:.2} ride {}",
            p.name,
            p.row,
            p.notes.len(),
            print(p),
            p.level,
            p.ride.len()
        );
    }
    Ok(())
}

fn start(song: &Song, from: u64) -> Result<(Host, Render), String> {
    let cfg = Config {
        rate: SR as u32,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&cfg).map_err(|e| format!("{e:?}"))?;
    host.seek_at(song, EngineFrame(0), SongFrame(from))
        .map_err(|e| format!("{e:?}"))?;
    Ok((host, Render::new(engine)))
}

fn pull(r: &mut Render, blocks: usize) -> Vec<f32> {
    let mut out = vec![0.0; blocks * Q * 2];
    r.pull(&mut out, 2);
    out
}

fn jump(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let t = Instant::now();
    let sheet: Sheet = score.sheet();
    let written = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let song = sheet.song(SR as u32)?;
    let built = t.elapsed().as_secs_f64() * 1000.0;
    println!("BUILD {name:<12} sheet {written:.1} ms, song {built:.1} ms");
    let sr = f64::from(SR);
    let total = length(score);
    let (_h, mut straight) = start(&song, 0)?;
    let whole = pull(&mut straight, (total * sr) as usize / Q);
    let (mut host, mut live) = start(&song, 0)?;
    pull(&mut live, 700);
    let blocks = 4 * SR as usize / Q;
    let late = song.latency() as usize * 2;
    for part in [0.11, 0.713, 0.29, 0.52, 0.86] {
        let from = (total * part * sr) as usize / Q * Q;
        let t = Instant::now();
        host.drain();
        host.seek_at(&song, live.engine().now(), SongFrame(from as u64))
            .map_err(|e| format!("{e:?}"))?;
        let took = t.elapsed().as_secs_f64() * 1000.0;
        let b = pull(&mut live, blocks);
        let (_h, mut fresh) = start(&song, from as u64)?;
        let f = pull(&mut fresh, blocks);
        let off = b
            .iter()
            .zip(&f)
            .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        let against: Vec<String> = [(0.0, 0.1), (0.1, 0.5), (0.5, 1.0), (1.0, 2.0), (2.0, 3.9)]
            .iter()
            .map(|(p, q)| {
                let at = |s: f64| (s * sr) as usize * 2 + late;
                let is = b.get(at(*p)..at(*q)).unwrap_or(&[]);
                let was = whole
                    .get(from * 2 + at(*p)..from * 2 + at(*q))
                    .unwrap_or(&[]);
                format!("{:+.1}", db(rms(is)) - db(rms(was)))
            })
            .collect();
        println!(
            "JUMP {name:<12} to {:6.1} s in {took:.2} ms | dB against playing through at 0-.1-.5-1-2-4 s: {} | furthest from a fresh start {off:.6}",
            from as f64 / sr,
            against.join(" ")
        );
    }
    Ok(())
}

fn cost(name: &str, score: &'static dyn Score) -> Result<(), String> {
    let t = Instant::now();
    let song = score.sheet().song(SR as u32)?;
    let built = t.elapsed().as_secs_f64() * 1000.0;
    let blocks = (length(score) * f64::from(SR)) as usize / 512;
    let mut best = (f64::MAX, f64::MAX);
    for _ in 0..2 {
        let (_h, mut r) = start(&song, 0)?;
        let mut buf = [0.0f32; 1024];
        let (mut all, mut slow) = (0.0f64, 0.0f64);
        for _ in 0..blocks {
            let t = Instant::now();
            r.pull(&mut buf, 2);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            all += ms;
            slow = slow.max(ms);
        }
        let a = all / (blocks as f64 * 512.0 / f64::from(SR));
        best = (best.0.min(a), best.1.min(slow));
    }
    println!(
        "COST {name:<12} {:6.1} ms a second, slowest 512 frames {:.2} ms, sheet and song in {built:.1} ms",
        best.0, best.1
    );
    Ok(())
}

/// Milliseconds a second of `sheet` takes, a minute of it from a third of the way in.
fn takes(sheet: &Sheet, from: f64) -> f64 {
    let Ok(song) = sheet.song(SR as u32) else {
        return f64::NAN;
    };
    let mut best = f64::MAX;
    for _ in 0..3 {
        let Ok((_h, mut r)) = start(&song, (from * f64::from(SR)) as u64) else {
            return f64::NAN;
        };
        let t = Instant::now();
        pull(&mut r, 60 * SR as usize / Q);
        best = best.min(t.elapsed().as_secs_f64() * 1000.0 / 60.0);
    }
    best
}

/// The same work on any machine: two minutes of a bare reverb, ms a second.
fn yard() -> f64 {
    use dsp_yard::*;
    let mut best = f64::MAX;
    for _ in 0..3 {
        let t = Instant::now();
        let mut y = 0.0f32;
        let mut bank = [[0.0f32; 2]; 64];
        for i in 0..120 * SR as usize {
            y = turn(&mut bank, (i % 997) as f32 * 1e-3 + y * 1e-3);
        }
        std::hint::black_box(y);
        best = best.min(t.elapsed().as_secs_f64() * 1000.0 / 120.0);
    }
    best
}

mod dsp_yard {
    /// A frame of 64 two-pole filters in a row.
    pub fn turn(bank: &mut [[f32; 2]; 64], x: f32) -> f32 {
        let mut x = x;
        for [a, b] in bank.iter_mut() {
            let v = x - *b;
            *a += 0.11 * v;
            *b += 0.13 * *a;
            x = 0.5 * x + *b * 0.4;
        }
        x
    }
}

fn parts(name: &str, score: &'static dyn Score) {
    let from = length(score) / 3.0;
    let whole = score.sheet();
    let with = |f: &dyn Fn(&mut Player)| {
        let mut s = whole.clone();
        s.players.iter_mut().for_each(f);
        takes(&s, from)
    };
    let unit = yard();
    let all = takes(&whole, from);
    println!(
        "PARTS {name:<11} yard {unit:.2} | all {all:.1} ({:.2} yards) | no rides {:.1} | no echo sends {:.1} | no sends {:.1} | no notes {:.1} | nobody {:.1}",
        all / unit,
        with(&|p| p.ride.clear()),
        with(&|p| p.echo = None),
        with(&|p| (p.echo, p.room) = (None, None)),
        with(&|p| p.notes.clear()),
        takes(
            &Sheet {
                players: Vec::new(),
                ..whole.clone()
            },
            from
        ),
    );
}

fn drops(score: &'static dyn Score) {
    let second = |beats: f64| (beats * 0.5 * f64::from(SR)) as usize * 2;
    for by in [0.0, -0.5, -1.0, -1.5, -3.0] {
        for bar in [27u32, 47, 85] {
            let mut sheet = score.sheet();
            for p in &mut sheet.players {
                if ["darkpad", "air pads"].contains(&p.row) {
                    p.level += by;
                }
            }
            let buf = render_sheet(&sheet, f64::from(bar) * 4.0, 2.5);
            let played = rms(buf.get(..second(3.0)).unwrap_or(&[]));
            let drop = rms(buf.get(second(4.0)..).unwrap_or(&[]));
            println!(
                "DROP new, pads {by:+.1} dB, bar {bar}: {played:.4} then {drop:.4}, {:.3}",
                drop / played
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("list");
    let asked = args.get(1..).unwrap_or(&[]);
    for (name, score) in pieces() {
        if asked.is_empty() || asked.iter().any(|a| a == name) {
            let done = match mode {
                "jump" => jump(name, score),
                "wav" => engine::music::write_wav(score, &format!("{name}-new.wav")),
                "parts" => {
                    parts(name, score);
                    Ok(())
                }
                "drop" => {
                    drops(score);
                    Ok(())
                }
                "cost" => cost(name, score),
                _ => list(name, score),
            };
            if let Err(e) = done {
                println!("REFUSED {name}: {e}");
            }
        }
    }
}
