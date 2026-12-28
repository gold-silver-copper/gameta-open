//! Scratch: guitars whose high notes, chords and low riffs change with a pickup that stays, each alone.
use synth::instruments::node::guitar::{self, Guitar, GuitarPreset, Pick};
use synth::mixer::{Config, Host, Render};
use synth::song::{Beat, EngineFrame, Note, SongBuilder, SongFrame, Tempo, TempoMap};

const RATE: u32 = 48_000;
/// Sixteenths: from, how many, the notes.
type Line = &'static [(i64, i64, &'static [f32])];

const TUNE: Line = &[(0, 4, &[64.0]), (4, 4, &[67.0]), (8, 8, &[71.0]), (16, 4, &[74.0]), (20, 4, &[72.0]), (24, 8, &[71.0]), (32, 4, &[76.0]), (36, 4, &[74.0]), (40, 8, &[79.0]), (48, 16, &[71.0])];
const PICKED: Line = &[(0, 8, &[52.0]), (2, 6, &[59.0]), (4, 4, &[64.0]), (6, 2, &[67.0]), (8, 8, &[71.0]), (12, 4, &[67.0]), (16, 8, &[50.0]), (18, 6, &[57.0]), (20, 4, &[62.0]), (22, 2, &[66.0]), (24, 8, &[69.0]), (28, 4, &[74.0]), (32, 8, &[48.0]), (34, 6, &[55.0]), (36, 4, &[64.0]), (38, 2, &[67.0]), (40, 8, &[76.0]), (48, 16, &[52.0, 59.0, 64.0, 67.0, 71.0])];
const LOW: Line = &[(0, 1, &[26.0]), (2, 1, &[26.0]), (3, 1, &[26.0]), (4, 4, &[29.0]), (8, 1, &[26.0]), (10, 1, &[26.0]), (12, 4, &[30.0]), (16, 1, &[26.0]), (17, 1, &[26.0]), (18, 1, &[29.0]), (20, 4, &[28.0]), (24, 8, &[33.0]), (32, 1, &[26.0]), (34, 1, &[26.0]), (36, 4, &[29.0]), (40, 8, &[28.0]), (48, 16, &[26.0])];
const CHORDS: Line = &[(0, 8, &[29.0, 36.0, 41.0]), (8, 8, &[33.0, 40.0, 45.0]), (16, 8, &[34.0, 41.0, 46.0]), (24, 8, &[31.0, 38.0, 43.0]), (32, 16, &[45.0, 48.0, 52.0, 57.0]), (48, 16, &[41.0, 45.0, 48.0, 53.0])];
/// Eighths around A2, down and up by turns.
const HANDS: Line = &[(0, 2, &[45.0]), (2, 2, &[45.0]), (4, 2, &[45.0]), (6, 2, &[45.0]), (8, 2, &[48.0]), (10, 2, &[45.0]), (12, 2, &[43.0]), (14, 2, &[45.0]), (16, 2, &[45.0]), (18, 2, &[45.0]), (20, 2, &[47.0]), (22, 2, &[45.0]), (24, 2, &[45.0]), (26, 2, &[43.0]), (28, 2, &[45.0]), (30, 2, &[45.0]), (32, 2, &[45.0]), (34, 2, &[45.0]), (36, 2, &[45.0]), (38, 2, &[45.0]), (40, 2, &[50.0]), (42, 2, &[48.0]), (44, 2, &[47.0]), (46, 2, &[45.0]), (48, 2, &[45.0]), (50, 2, &[45.0]), (52, 2, &[43.0]), (54, 2, &[43.0]), (56, 8, &[45.0])];
const WALK: Line = &[(0, 4, &[28.0]), (4, 2, &[31.0]), (6, 2, &[33.0]), (8, 8, &[35.0]), (16, 4, &[40.0]), (20, 4, &[38.0]), (24, 8, &[33.0]), (32, 4, &[43.0]), (36, 4, &[40.0]), (40, 8, &[35.0]), (48, 16, &[28.0])];

fn main() {
    let all: &[(&str, GuitarPreset, Line, bool)] = &[
        ("lead guitar, a high tune", guitar::LEAD_GUITAR, TUNE, false),
        ("clean, picked chords", guitar::CLEAN, PICKED, false),
        ("thall, a low riff", guitar::THALL, LOW, true),
        ("guitar, a low riff", guitar::GUITAR, LOW, true),
        ("thall, chords", guitar::THALL, CHORDS, true),
        ("guitar, chords", guitar::GUITAR, CHORDS, true),
        ("sludge, chords", guitar::SLUDGE, CHORDS, true),
        ("bass guitar, a walk up", guitar::BASSGTR, WALK, false),
        ("guitar, down and up around A2", guitar::GUITAR, HANDS, false),
        ("eight string, down and up around A2", guitar::EIGHT_STRING, HANDS, false),
    ];
    for (n, (name, preset, line, two)) in all.iter().enumerate() {
        let held = Tempo::hold(120_000).unwrap();
        let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, held)]).unwrap();
        let mut s = SongBuilder::new(map);
        let mut patch = preset.patch;
        patch.double = 0.0;
        for side in 0..if *two { 2u16 } else { 1 } {
            let g = s.add(Guitar::with(patch).tuned(26.0).seed(11 + 18 * u32::from(side)));
            if *two {
                s.output(g, 0, side);
            } else {
                s.output_pair(g.pair(), [0, 1]);
            }
            for (k, (at, long, pitches)) in line.iter().enumerate() {
                let up = std::ptr::eq(line.as_ptr(), HANDS.as_ptr()) && k % 2 == 1;
                let touch = if up { dsp::Touch::Up } else { dsp::Touch::Picked };
                for p in *pitches {
                    s.note(g, Note::new(Beat::parts::<4>(*at), Beat::parts::<4>(*long), Pick::at(*p).touch(touch)).velocity(0.85));
                }
            }
        }
        let song = s.build().unwrap();
        let cfg = Config { rate: RATE, channels: 2, ..Config::default() };
        let (mut host, engine) = Host::new(&cfg).unwrap();
        host.seek_at(&song, EngineFrame(0), SongFrame(0)).unwrap();
        let mut x = vec![0.0f32; 2 * 9 * RATE as usize];
        let mut render = Render::new(engine);
        x.chunks_mut(512).for_each(|b| render.pull(b, 2));
        let loud = dsp::measure::loudness(&x, RATE as f32);
        println!("{} {name}\t{loud:.2} LUFS", n + 1);
        let by = 10f32.powf((-20.0 - loud) / 20.0);
        x.iter_mut().for_each(|v| *v *= by);
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&format!("{}.wav", n + 1))).unwrap();
        w.push(&x).unwrap();
        w.finish().unwrap();
    }
}
