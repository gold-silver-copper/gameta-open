//! The contact sheet: each etude from its drop, dry then wet, matched in
//! loudness, laid end to end, with a table of what was done to each clip.
//!
//! Per etude: the dry clip ([`synth::song::Song::dry`]), 0.7 s of silence, the wet
//! clip, 1.5 s of silence. The two clips of a pair are each turned to
//! [`TARGET`] LUFS; where that would put either over [`CEILING`] dBTP, both
//! are lowered together, by the same amount, and the pair is flagged
//! ([`dsp::measure::match_pair`]). A sheet never overwrites a file: its WAV
//! and its table are made new, or not at all.

use crate::etudes::{self, Etude, RATE};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The loudness a pair is matched to (LUFS), and the true peak no clip may
/// pass once matched (dBTP).
pub const TARGET: f32 = -20.0;
pub const CEILING: f32 = -1.0;
/// Seconds each clip fades in and out over on the sheet (after it is
/// matched and measured): a clip cut from the middle of its song starts and
/// ends at silence, with no click.
pub const FADE: f32 = 0.004;

/// `clip` (interleaved stereo at `rate`) faded in and out over [`FADE`] on a
/// raised cosine: its first and last frames silent.
fn fade(clip: &mut [f32], rate: f32) {
    let frames = clip.len() / 2;
    let n = ((FADE * rate) as usize).min(frames / 2).max(1);
    for i in 0..n {
        let w = 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / n as f32).cos();
        for at in [i, frames - 1 - i] {
            for c in 0..2 {
                if let Some(v) = clip.get_mut(2 * at + c) {
                    *v *= w;
                }
            }
        }
    }
}

/// Silence after a dry clip, and after a wet one (s).
pub const BETWEEN: f32 = 0.7;
pub const AFTER: f32 = 1.5;

/// One clip of the sheet, as its table has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub etude: &'static str,
    /// `dry` or `wet`.
    pub clip: &'static str,
    /// Where it starts on the sheet, and how long it is (s, to the
    /// microsecond: within a frame).
    pub start: f32,
    pub duration: f32,
    /// Its loudness before matching (LUFS), the gain it was given (dB), and
    /// its true peak after (dBTP).
    pub loudness: f32,
    pub gain: f32,
    pub peak: f32,
    /// How far its pair was lowered together under the ceiling (dB; 0: not).
    pub lowered: f32,
    /// The bars the clip holds, at its tempo, and the etude's measure of it
    /// (its value; on the wet clip, how many times the dry clip's it is,
    /// against the threshold).
    pub measure: String,
}

impl Row {
    /// The row as a line of the table, tab-separated, flagged where its pair
    /// was lowered.
    pub fn line(&self) -> String {
        let flag = if self.lowered > 0.0 {
            format!("lowered {:.2} dB to hold {CEILING} dBTP", self.lowered)
        } else {
            "-".to_string()
        };
        format!(
            "{}\t{}\t{:.6}\t{:.6}\t{:.2}\t{:+.2}\t{:.2}\t{}\t{}",
            self.etude,
            self.clip,
            self.start,
            self.duration,
            self.loudness,
            self.gain,
            self.peak,
            flag,
            self.measure
        )
    }
}

/// The table's first line.
pub const HEADER: &str = "etude\tclip\tstart_s\tduration_s\tloudness_lufs\tgain_db\t\
                          true_peak_dbtp\tflag\tmeasure";

/// The table that goes with a sheet's WAV: beside it, `.txt`.
pub fn table_path(wav: &Path) -> PathBuf {
    wav.with_extension("txt")
}

/// Makes `path` new for writing: refused if anything is there.
pub(crate) fn new_file(path: &Path) -> Result<std::fs::File, String> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e} (the lab never overwrites a file)", path.display()))
}

/// An etude's song as it makes it, and that song made dry: one pair, one
/// clock.
pub fn pair(etude: &Etude) -> Result<(synth::song::Song, synth::song::Song), String> {
    let wet = etudes::song(etude)?;
    let dry = wet
        .dry()
        .map_err(|e| format!("{} made dry: {e:?}", etude.name))?;
    Ok((wet, dry))
}

/// Frames `from..to` of `song`, past its latency: interleaved stereo (its
/// channels 0 and 1).
fn cut(song: &synth::song::Song, from: usize, to: usize, name: &str) -> Result<Vec<f32>, String> {
    let late = song.latency() as usize;
    let end = to + late;
    let all = synth::mixer::render(song, end, 2).map_err(|e| format!("{name}: {e:?}"))?;
    let channels = all.len() / end.max(1);
    Ok(all
        .chunks(channels.max(1))
        .skip(from + late)
        .flat_map(|f| {
            [
                f.first().copied().unwrap_or(0.0),
                f.get(1).copied().unwrap_or(0.0),
            ]
        })
        .collect())
}

/// `song`'s clip of `etude`: its window's bars, where `song` puts them.
fn window(etude: &Etude, song: &synth::song::Song) -> Result<Vec<f32>, String> {
    let (first, end) = etude.window()?;
    let (from, to) = (
        etudes::bar_frame(song, first)?,
        etudes::bar_frame(song, end)?,
    );
    cut(song, from, to, etude.name)
}

/// A whole etude wet (or dry), from its start to two seconds past its last
/// bar.
pub fn whole(etude: &Etude, dry: bool) -> Result<Vec<f32>, String> {
    let (wet, made_dry) = pair(etude)?;
    let song = if dry { &made_dry } else { &wet };
    let to = etudes::bar_frame(song, etude.length)? + 2 * RATE as usize;
    cut(song, 0, to, etude.name)
}

/// Beats a minute in `song` where bar `bar` starts (a clip's tempo, where
/// a song changes tempo before it).
fn bpm(song: &synth::song::Song, bar: usize) -> Result<f64, String> {
    let at = crate::etudes::sixteenths(bar * crate::etudes::GRID);
    let per = song
        .map()
        .frames_per_beat(at)
        .map_err(|e| format!("{e:?}"))?;
    Ok(60.0 * f64::from(song.rate()) / per.max(1.0))
}

/// A WAV made new at `path` (refused if anything is there), open for
/// writing: whatever is written goes into this file and no other, even if
/// another puts a file at that name meanwhile (the name is never opened
/// again).
pub fn reserve_wav(path: &Path) -> Result<synth::play::wav::Writer, String> {
    synth::play::wav::Writer::create_new(path)
        .map_err(|e| format!("{}: {e} (the lab never overwrites a file)", path.display()))
}

/// `samples` written whole into a WAV the lab made ([`reserve_wav`]).
pub fn fill_wav(mut wav: synth::play::wav::Writer, samples: &[f32]) -> Result<(), String> {
    wav.push(samples)
        .and_then(|()| wav.finish())
        .map_err(|e| format!("writing a WAV: {e}"))
}

/// Writes `samples` (rendered already) to a WAV at `path` made new
/// (refused if anything is there), through the file made.
pub fn write_new(path: &Path, samples: &[f32]) -> Result<(), String> {
    fill_wav(reserve_wav(path)?, samples).map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether `path` still names `file` (no other has put a file there since it
/// was made): what may be taken back after a failure. Where that cannot be
/// told, it is not taken back.
pub(crate) fn still_ours(path: &Path, file: &std::fs::File) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(path), file.metadata()) {
            (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (path, file);
        false
    }
}

/// The contact sheet of `etudes`: its samples and its rows, written to `wav`
/// and its table ([`table_path`]), both new. A name already taken is
/// refused before anything is rendered; the files are made only once every
/// clip has rendered, so a sheet that fails to render leaves nothing behind;
/// each is written through the file made, so a file another puts at its
/// name meanwhile is never touched.
pub fn sheet(etudes: &[Etude], wav: &Path) -> Result<(Vec<f32>, Vec<Row>), String> {
    let table = table_path(wav);
    for p in [wav, table.as_path()] {
        if p.exists() {
            return Err(format!(
                "{}: there already (the lab never overwrites a file)",
                p.display()
            ));
        }
    }
    let rate = RATE as f32;
    let gap = |s: f32| vec![0.0f32; 2 * (s * rate) as usize];
    let mut out = Vec::new();
    let mut rows = Vec::new();
    for e in etudes {
        let (wet_song, dry_song) = pair(e)?;
        let mut dry = window(e, &dry_song)?;
        let mut wet = window(e, &wet_song)?;
        let pair = dsp::measure::match_pair([&mut dry, &mut wet], rate, TARGET, CEILING);
        let (first, end) = e.window()?;
        let bpm = bpm(&wet_song, first)?;
        let bars = format!("bars {}-{end} of {} at {bpm:.0} bpm", first + 1, e.length);
        let measured = e.measure.map(|m| ((m.of)(&dry), (m.of)(&wet), m));
        for (k, (name, samples)) in [("dry", &dry), ("wet", &wet)].into_iter().enumerate() {
            let shown = |v: Option<f32>| v.map_or("undefined".to_string(), |v| format!("{v:.2}"));
            let measure = match measured {
                None => bars.clone(),
                Some((d, _, m)) if k == 0 => format!("{bars}; {} {}", m.name, shown(d)),
                Some((d, w, m)) => {
                    let times = d.zip(w).filter(|(d, _)| *d > 0.0).map(|(d, w)| w / d);
                    format!(
                        "{bars}; {} {}: {} times the dry's (at least {})",
                        m.name,
                        shown(w),
                        shown(times),
                        m.by
                    )
                }
            };
            rows.push(Row {
                etude: e.name,
                clip: name,
                start: (out.len() / 2) as f32 / rate,
                duration: (samples.len() / 2) as f32 / rate,
                loudness: pair.loudness.get(k).copied().unwrap_or(f32::NEG_INFINITY),
                gain: pair.gain.get(k).copied().unwrap_or(0.0),
                peak: pair.peak.get(k).copied().unwrap_or(f32::NEG_INFINITY),
                lowered: pair.lowered,
                measure,
            });
            let from = out.len();
            out.extend_from_slice(samples);
            if let Some(clip) = out.get_mut(from..) {
                fade(clip, rate);
            }
            out.extend(gap(if k == 0 { BETWEEN } else { AFTER }));
        }
    }
    let mut text = String::from(HEADER);
    text.push('\n');
    for r in &rows {
        text.push_str(&r.line());
        text.push('\n');
    }
    // Both files made new and written through the files made, never by
    // name again: the table first (it can be told apart from another's, so
    // it is taken back if the WAV's name has been taken meanwhile), then the
    // WAV. A write that fails after both are made leaves them, named.
    let mut table_file = new_file(&table)?;
    let made = match reserve_wav(wav) {
        Ok(made) => made,
        Err(e) => {
            if still_ours(&table, &table_file) {
                let _ = std::fs::remove_file(&table);
            }
            return Err(e);
        }
    };
    let written = table_file
        .write_all(text.as_bytes())
        .map_err(|e| format!("{}: {e}", table.display()))
        .and_then(|()| fill_wav(made, &out));
    if let Err(e) = written {
        return Err(format!(
            "{e} ({} and {} were made and are left as they are)",
            wav.display(),
            table.display()
        ));
    }
    Ok((out, rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::etudes::{Lane, Mark};

    /// An etude's clip, dry or wet: interleaved stereo.
    pub fn clip(etude: &Etude, dry: bool) -> Result<Vec<f32>, String> {
        let (wet, made_dry) = pair(etude)?;
        window(etude, if dry { &made_dry } else { &wet })
    }

    /// An etude's clips, dry then wet, from one built pair.
    pub fn clips(etude: &Etude) -> Result<(Vec<f32>, Vec<f32>), String> {
        let (wet, dry) = pair(etude)?;
        Ok((window(etude, &dry)?, window(etude, &wet)?))
    }

    /// One bar of each etude from its clip's first: short enough to render in a test.
    fn short() -> Vec<Etude> {
        etudes::ETUDES
            .iter()
            .map(|e| Etude { bars: 1, ..*e })
            .collect()
    }

    /// A folder of its own for one test, on the disk `TMPDIR` names.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("substrate-lab-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Each pair on the sheet is matched: the clips as written read the
    /// target within 0.1 LU (both lowered by the same amount where flagged),
    /// each pair within 0.1 LU of each other, under the ceiling; and the
    /// table has a line a clip.
    #[test]
    fn a_sheet_matches_each_pair_and_tables_it() {
        let dir = scratch("match");
        let wav = dir.join("sheet.wav");
        let (out, rows) = sheet(&short(), &wav).unwrap();
        let rate = RATE as f32;
        let at = |r: &Row| {
            let a = 2 * (r.start * rate).round() as usize;
            let n = 2 * (r.duration * rate).round() as usize;
            out.get(a..a + n).unwrap().to_vec()
        };
        for pair in rows.chunks(2) {
            let [dry, wet] = pair else { panic!("a pair") };
            let (ld, lw) = (
                dsp::measure::loudness(&at(dry), rate),
                dsp::measure::loudness(&at(wet), rate),
            );
            assert!((ld - lw).abs() < 0.1, "{}: {ld} against {lw}", dry.etude);
            assert!(
                (ld - (TARGET - dry.lowered)).abs() < 0.1,
                "{}: {ld}",
                dry.etude
            );
            assert_eq!(dry.lowered, wet.lowered);
            for r in pair {
                assert!(r.peak <= CEILING + 0.01, "{}: {}", r.etude, r.peak);
                // (Faded in and out: it starts and ends at silence, with no
                // click into or out of the gaps.)
                let clip = at(r);
                let ends = [clip.get(..2), clip.get(clip.len() - 2..)];
                assert!(
                    ends.iter().flatten().all(|e| e.iter().all(|v| *v == 0.0)),
                    "{} {}: not at silence at its ends",
                    r.etude,
                    r.clip
                );
            }
        }
        let text = std::fs::read_to_string(table_path(&wav)).unwrap();
        assert_eq!(text.lines().count(), 1 + rows.len());
        assert!(std::fs::metadata(&wav).unwrap().len() > 44);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A second sheet into the same file is refused, and leaves the first's
    /// WAV and table as they were.
    #[test]
    fn rerunning_into_the_same_file_is_refused() {
        let dir = scratch("again");
        let wav = dir.join("sheet.wav");
        let one = &short()[..1];
        sheet(one, &wav).unwrap();
        let before = (
            std::fs::read(&wav).unwrap(),
            std::fs::read(table_path(&wav)).unwrap(),
        );
        assert!(sheet(one, &wav).is_err());
        let after = (
            std::fs::read(&wav).unwrap(),
            std::fs::read(table_path(&wav)).unwrap(),
        );
        assert!(before == after, "the first sheet was touched");
        // (Its table alone there is refused too.)
        std::fs::remove_file(&wav).unwrap();
        assert!(sheet(one, &wav).is_err());
        assert!(!wav.exists(), "nothing made");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A pair lowered under the ceiling is flagged in its line; one that was
    /// not, not.
    #[test]
    fn a_lowered_pair_is_flagged() {
        let row = Row {
            etude: "e",
            clip: "wet",
            start: 0.0,
            duration: 1.0,
            loudness: -30.0,
            gain: 8.0,
            peak: -1.0,
            lowered: 2.0,
            measure: String::new(),
        };
        assert!(row.line().contains("lowered 2.00 dB"));
        let calm = Row {
            lowered: 0.0,
            ..row
        };
        assert!(!calm.line().contains("lowered"));
    }

    /// `song`'s first `frames` frames pulled `size` frames at a time, as a
    /// caller with that buffer does: its channels 0 and 1, interleaved.
    fn pulled(song: &synth::song::Song, frames: usize, size: usize) -> Vec<f32> {
        let config = synth::mixer::Config {
            rate: RATE,
            ..synth::mixer::Config::default()
        };
        let (mut host, engine) = synth::mixer::Host::new(&config).unwrap();
        host.seek_at(song, synth::song::EngineFrame(0), synth::song::SongFrame(0))
            .unwrap();
        let mut r = synth::mixer::Render::new(engine);
        let mut out = vec![0.0; frames * 2];
        for chunk in out.chunks_mut(size * 2) {
            r.pull(chunk, 2);
        }
        out
    }

    /// Every etude builds, its dry self builds, and both sound from the drop,
    /// finite and under the master's ceiling; each renders the same twice in
    /// one run, and the same pulled through a caller's buffers of 199 and
    /// 1024 frames. An etude with a measure: its dry and wet clips (its whole
    /// window, matched as the sheet matches them) differ by it, the wet's at
    /// least its threshold times the dry's.
    #[test]
    fn every_etude_builds_wet_and_dry() {
        // (The master's own ceiling, as every etude's master has it.)
        let ceiling = 10f32.powf(dsp::MasterSettings::BAND.ceiling_db / 20.0) * 1.001;
        for e in short() {
            for dry in [false, true] {
                let c = clip(&e, dry).unwrap();
                assert!(c.iter().all(|v| v.is_finite()), "{}", e.name);
                assert!(dsp::measure::rms(&c) > 1e-3, "{} {dry}", e.name);
                assert!(
                    dsp::measure::peak(&c) <= ceiling,
                    "{} {dry}: over the ceiling",
                    e.name
                );
                assert!(c == clip(&e, dry).unwrap(), "{} {dry}: twice", e.name);
                let (wet, made_dry) = pair(&e).unwrap();
                let song = if dry { made_dry } else { wet };
                let frames = etudes::bar_frame(&song, e.from + 1).unwrap();
                let whole = pulled(&song, frames, frames);
                for size in [199, 1024] {
                    assert!(
                        pulled(&song, frames, size) == whole,
                        "{} {dry}: buffers of {size}",
                        e.name
                    );
                }
            }
        }
        for e in etudes::ETUDES {
            let Some(m) = e.measure else { continue };
            let (mut dry, mut wet) = clips(e).unwrap();
            dsp::measure::match_pair([&mut dry, &mut wet], RATE as f32, TARGET, CEILING);
            let (Some(d), Some(w)) = ((m.of)(&dry), (m.of)(&wet)) else {
                panic!("{}: {} undefined", e.name, m.name);
            };
            assert!(
                d > 0.0 && w >= m.by * d,
                "{}: {} {w} wet, {d} dry: under {} times",
                e.name,
                m.name,
                m.by
            );
            // A static brightening of the dry clip (a first-order high boost,
            // the treble up some 12 dB, and one over three times as strong)
            // stays under it: the movement is the wet's, not an EQ's. (The
            // measure is not blind to a static boost of what moves:
            // `dsp::measure::wub` says how far, so this is checked here.)
            for k in [3.0, 10.0] {
                let mut last = [0.0f32; 2];
                let bright: Vec<f32> = (dry.iter().enumerate())
                    .map(|(i, x)| {
                        let c = &mut last[i % 2];
                        let y = x + k * (x - 0.9 * *c);
                        *c = *x;
                        y
                    })
                    .collect();
                let b = (m.of)(&bright).unwrap_or(f32::INFINITY);
                assert!(
                    b < m.by * d,
                    "{}: the dry clip brightened ({k}) passes: {} {b} against {d}",
                    e.name,
                    m.name
                );
            }
            // And two narrow bells (24 dB up at 450 Hz and 14 kHz, Q 6) on
            // the dry clip: a coloration inside an octave, not across it.
            let rate = RATE as f32;
            let mut bells = [0, 1].map(|_| {
                [
                    dsp::Biquad::peak(rate, 450.0, 6.0, 24.0),
                    dsp::Biquad::peak(rate, 14_000.0, 6.0, 24.0),
                ]
            });
            let belled: Vec<f32> = (dry.iter().enumerate())
                .map(|(i, x)| {
                    let [a, b] = &mut bells[i % 2];
                    dsp::Part::run(b, dsp::Part::run(a, *x))
                })
                .collect();
            let b = (m.of)(&belled).unwrap_or(f32::INFINITY);
            assert!(
                b < m.by * d,
                "{}: the dry clip belled passes: {} {b} against {d}",
                e.name,
                m.name
            );
        }
    }

    /// B3. What a dry song keeps of an effect bus adds no level of its own:
    /// - The isolated guitar bus through `drive_bus` made dry matches the
    ///   direct guitar bus within 0.01 LU (unity magnitude; only the 180 Hz
    ///   Linkwitz-Riley all-pass phase changes).
    /// - Every non-drive effect in `through-effects` (gate chops, echo throws,
    ///   room swell) leaves the full-band dry render unchanged within 0.001 LU.
    /// - On the full band (`it-plays` against `through-effects`), rotating the
    ///   guitar bus's phase at 180 Hz against the un-rotated kick and bass on
    ///   shared sixteenths before the master's glue compressor and limiter
    ///   shifts the 2-bar dry mix slightly (within 0.15 LU) even at 0.000 dB
    ///   bus gain.
    #[test]
    fn two_dry_renders_of_one_score_are_equally_loud() {
        let two = |e: &Etude| Etude { bars: 2, ..*e };
        let rate = RATE as f32;
        let e0 = two(&etudes::ETUDES[0]);

        let [g_plain, g_drive] = [None, etudes::THROUGH.drive].map(|drive| {
            let dry = etudes::guitars_bus(&etudes::THALL, drive)
                .unwrap()
                .dry()
                .unwrap();
            dsp::measure::loudness(&window(&e0, &dry).unwrap(), rate)
        });
        assert!(
            (g_plain - g_drive).abs() < 0.01,
            "guitar bus dry level shifted: {g_plain} against {g_drive} LUFS"
        );

        let a = dsp::measure::loudness(&clip(&e0, true).unwrap(), rate);
        let no_drive_fx = etudes::Effects {
            drive: None,
            ..etudes::THROUGH
        };
        let no_drive_song = etudes::band(&etudes::THALL, no_drive_fx, "no-drive")
            .unwrap()
            .dry()
            .unwrap();
        let no_drive = dsp::measure::loudness(&window(&e0, &no_drive_song).unwrap(), rate);
        assert!(
            (a - no_drive).abs() < 0.001,
            "non-drive effects leaked into dry mix: {a} against {no_drive} LUFS"
        );

        let b = dsp::measure::loudness(&clip(&two(&etudes::ETUDES[1]), true).unwrap(), rate);
        assert!(
            (a - b).abs() < 0.15,
            "full-band dry mix shifted past all-pass bound: {a} against {b} LUFS"
        );
    }

    /// A score with no tempo: nothing builds.
    const STILL: etudes::Score = etudes::Score {
        mbpm: 0,
        ..etudes::THALL
    };

    /// D1t. A sheet whose render fails leaves no file behind, so the same
    /// name can be tried again.
    #[test]
    fn a_failed_sheet_leaves_no_files() {
        let dir = scratch("failed");
        let wav = dir.join("sheet.wav");
        let broken = [Etude {
            name: "still",
            from: 0,
            bars: 1,
            make: || etudes::band(&STILL, etudes::PLAIN, "still"),
            ..etudes::ETUDES[0]
        }];
        assert!(sheet(&broken, &wav).is_err());
        assert!(
            !wav.exists() && !table_path(&wav).exists(),
            "files left behind"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A score one of whose bars is a sixteenth short.
    const SHORT: etudes::Score = etudes::Score {
        snare: Lane {
            bars: &["----------------", "--------s-----g"],
            ..etudes::THALL.snare
        },
        riff: Lane {
            bars: &["x---------------", "x---------------"],
            ..etudes::THALL.riff
        },
        bass: Lane {
            bars: &["o---------------", "o---------------"],
            ..etudes::THALL.bass
        },
        metal: Lane {
            bars: &["c---------------", "c---------------"],
            ..etudes::THALL.metal
        },
        pad: &[],
        ..etudes::THALL
    };

    /// D2t. A score whose lanes are not whole bars of one length is refused,
    /// not shifted; so is a lane holding a mark it plays short, and a song
    /// at a rate not the lab's.
    #[test]
    fn a_score_with_a_short_bar_is_refused() {
        let e = Etude {
            name: "short",
            from: 0,
            bars: 2,
            make: || etudes::band(&SHORT, etudes::PLAIN, "short"),
            ..etudes::ETUDES[0]
        };
        assert!(etudes::song(&e).is_err());
        // A lane is read once into its hits, each where it is and how long
        // it is held; one a sixteenth short, with a letter it does not know,
        // or holding a mark it plays short is refused (not a silent rest or
        // a silently short note); so is a window with no bars or past the
        // etude's length, or one whose end does not fit a number.
        const SHORT_K: &[Mark<char>] = &[Mark::short('k', 'k'), Mark::short('o', 'o')];
        const HELD_K: &[Mark<char>] = &[Mark::held('k', 'k'), Mark::held('o', 'o')];
        let lane = |marks, bars| Lane {
            name: "kicks",
            marks,
            bars,
        };
        let held = &["k===------------", "--o=------------"];
        let hit = |at, is, len| etudes::Hit { at, is, len };
        assert_eq!(
            lane(HELD_K, held).hits(2),
            Ok(vec![hit(0, 'k', 4), hit(18, 'o', 2)])
        );
        assert!(lane(SHORT_K, held).hits(2).is_err(), "a short mark held");
        let short = &["k---------------", "k--------------"];
        assert!(lane(SHORT_K, short).hits(2).is_err(), "a short bar");
        let wrong = &["k---------------", "k-------x-------"];
        assert!(lane(SHORT_K, wrong).hits(2).is_err(), "a stray letter");
        let first = &["=---------------", "k---------------"];
        assert!(lane(HELD_K, first).hits(2).is_err(), "a hold of nothing");
        assert!(lane(SHORT_K, &["k---------------"]).hits(2).is_err());
        // (Its alphabet: a mark signed as a rest, or a sign twice.)
        const RESERVED: &[Mark<char>] = &[Mark::short('k', 'k'), Mark::short('-', '-')];
        const TWICE: &[Mark<char>] = &[Mark::short('k', 'k'), Mark::held('k', 'K')];
        let whole = &["k---------------", "k---------------"];
        assert!(lane(RESERVED, whole).hits(2).is_err(), "a mark signed '-'");
        assert!(lane(TWICE, whole).hits(2).is_err(), "a sign twice");
        // (An empty song at `rate`.)
        fn empty(rate: u32) -> Result<synth::song::Song, etudes::Refused> {
            let tempo = synth::song::Tempo::hold(120_000).map_err(|e| format!("{e:?}"))?;
            let origin = (synth::song::Beat::ZERO, synth::song::SongFrame(0));
            let map = synth::song::TempoMap::anchored(rate, origin, &[(synth::song::Beat::ZERO, tempo)])
                .map_err(|e| format!("{e:?}"))?;
            synth::song::SongBuilder::new(map)
                .build()
                .map_err(|e| format!("{e:?}"))
        }
        let lab = Etude {
            from: 0,
            bars: 2,
            make: || empty(etudes::RATE),
            ..etudes::ETUDES[0]
        };
        assert!(etudes::song(&lab).is_ok(), "a song at the lab's rate");
        let other = Etude {
            make: || empty(48_000),
            ..lab
        };
        assert!(etudes::song(&other).is_err(), "a song at 48 kHz");
        for (from, bars) in [(0, 0), (9, 2), (usize::MAX, 2)] {
            let e = Etude {
                from,
                bars,
                ..etudes::ETUDES[0]
            };
            assert!(etudes::song(&e).is_err(), "a window of {bars} from {from}");
        }
    }

    /// J6. The lab makes a WAV exclusively (a name taken is refused) and
    /// writes it only through the file it made: a file put at the name after
    /// it was made (another process's) is left as it was, and what the lab
    /// wrote is in its own file (kept here under another name).
    #[test]
    fn a_wav_is_written_through_the_file_the_lab_made() {
        let dir = scratch("handle");
        let (wav, ours) = (dir.join("clip.wav"), dir.join("ours.wav"));
        std::fs::write(&wav, b"taken").unwrap();
        assert!(reserve_wav(&wav).is_err(), "a taken name");
        std::fs::remove_file(&wav).unwrap();
        let made = reserve_wav(&wav).unwrap();
        // (Kept under another name: a second link to the same file.)
        std::fs::hard_link(&wav, &ours).unwrap();
        std::fs::remove_file(&wav).unwrap();
        std::fs::write(&wav, b"someone else's").unwrap();
        fill_wav(made, &[0.25; 2_000]).unwrap();
        assert_eq!(std::fs::read(&wav).unwrap(), b"someone else's");
        assert_eq!(std::fs::metadata(&ours).unwrap().len(), 44 + 2 * 2_000);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
