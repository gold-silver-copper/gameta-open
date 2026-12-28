//! Scratch: how far trap's 808 stands from the rest, scene by scene: of the mix as it is
//! heard, and of each group alone (through a master that does nothing), 25-85 Hz and
//! 250 Hz-12 kHz. It fails so that it is printed.
use super::super::play::{self, Player, Song};
use crate::pattern::{lower::RATE, measure};
use std::collections::BTreeSet;
use std::rc::Rc;

const BANDS: [(f32, f32); 3] = [(25.0, 85.0), (85.0, 250.0), (250.0, 12_000.0)];

fn only(song: &Song, keep: impl Fn(&Player) -> bool) -> Song {
    let names: BTreeSet<Rc<str>> = song.players.iter().filter(|p| keep(p)).map(|p| p.name.clone()).collect();
    let mut s = song.clone();
    s.music.events.retain(|e| e.part.as_ref().is_none_or(|n| names.contains(n)));
    s
}

fn heard(song: &Song, plain: bool) -> Option<Vec<f32>> {
    let mut s = play::score(song).ok()?.0;
    if plain {
        let m = &mut s.chart.desk.master;
        (m.ratio, m.makeup_db, m.drive, m.ceiling_db) = (1.0, -12.0, 0.0, 0.0);
    }
    let x = measure::render(&s, 0.0).ok()?;
    Some(x.chunks(2).map(|f| 0.5 * (f[0] + f.get(1).copied().unwrap_or(0.0))).collect())
}

fn part(k: u64) {
    for &n in SONGS[k as usize] {
        let page = crate::vau::page("trap", n).unwrap();
        let song = crate::vau::song("page", &page, crate::vau::books::shelf).unwrap();
        let score = play::score(&song).unwrap().0;
        let bpm = score.chart.bpm.get();
        let style = page.split("(style ").nth(1).and_then(|s| s.split(')').next()).unwrap_or("?").to_owned();
        for p in &song.players {
            println!("PLAYER {n} {} {} said {:.2} own {:.2} fader {:.2}", p.name, p.row.word, p.channel.level - p.row.own_level(), p.row.own_level(), p.channel.level);
        }
        let low = |p: &Player| &*p.name == "low808";
        let growls = |p: &Player| ["growl", "rasp"].contains(&&*p.name);
        let drums = |p: &Player| ["kick", "clap", "hats", "tape"].contains(&&*p.name);
        let groups: [(&str, Option<Vec<f32>>); 5] = [
            ("mix", heard(&song, false)),
            ("low808", heard(&only(&song, low), true)),
            ("growls", heard(&only(&song, growls), true)),
            ("drums", heard(&only(&song, drums), true)),
            ("rest", heard(&only(&song, |p| !low(p) && !growls(p) && !drums(p)), true)),
        ];
        for (k, s) in score.chart.sections.iter().enumerate() {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            let (i, j) = (measure::frame(a, bpm, RATE as f32), measure::frame(b, bpm, RATE as f32));
            let mut out = format!("SCENE {n} {style} {k} {} {:?} {a} {b}", s.name.replace(' ', "-"), s.role);
            for (name, x) in &groups {
                let x = x.as_ref().and_then(|x| x.get(i..j.min(x.len()))).unwrap_or(&[]);
                let p = dsp::measure::band_power(x, RATE as f32, 16_384, 8_192, &BANDS);
                out += &format!(" {name} {:.1} {:.1} {:.1}", dsp::measure::db(p[0]), dsp::measure::db(p[1]), dsp::measure::db(p[2]));
            }
            println!("{out}");
        }
    }
    panic!("so that it is printed");
}

macro_rules! parts { ($($n:ident $k:literal)*) => { $(#[test] fn $n() { part($k); })* } }
parts! { density_0 0 density_1 1 density_2 2 density_3 3 density_4 4 density_5 5 density_6 6 density_7 7 density_8 8 density_9 9 density_10 10 density_11 11 density_12 12 }
const SONGS: [&[u64]; 13] = [&[41, 57, 70, 83, 96], &[42, 58, 71, 84, 97], &[43, 59, 72, 85, 98], &[44, 60, 73, 86, 99], &[46, 61, 74, 87, 100], &[49, 62, 75, 88], &[50, 63, 76, 89], &[51, 64, 77, 90], &[52, 65, 78, 91], &[53, 66, 79, 92], &[54, 67, 80, 93], &[55, 68, 81, 94], &[56, 69, 82, 95]];
