//! What a WAV file written here is: a 44-byte header that tells the truth
//! about what follows, and every sample within half a step of what was given.

use super::*;
use std::path::PathBuf;

/// A path of this test's own in the temp dir, removed when dropped.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let file = format!("play-wav-{}-{name}.wav", std::process::id());
        let path = std::env::temp_dir().join(file);
        let _ = std::fs::remove_file(&path);
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

/// Checks the header against the file's real length and gives the samples.
fn read(path: &Path) -> Vec<i16> {
    let bytes = std::fs::read(path).unwrap();
    assert!(bytes.len() >= 44, "a WAV file has a 44-byte header");
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(&bytes[12..16], b"fmt ");
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(u32_at(&bytes, 4) as usize, bytes.len() - 8, "the RIFF size");
    assert_eq!(
        u32_at(&bytes, 40) as usize,
        bytes.len() - 44,
        "the data size"
    );
    assert_eq!(u32_at(&bytes, 16), 16, "a plain PCM format block");
    assert_eq!(u16_at(&bytes, 20), 1, "PCM");
    assert_eq!(u16_at(&bytes, 22), 2, "stereo");
    assert_eq!(u32_at(&bytes, 24), SR as u32);
    assert_eq!(u16_at(&bytes, 34), 16, "bits a sample");
    assert_eq!(u16_at(&bytes, 32), 4, "bytes a frame");
    assert_eq!(u32_at(&bytes, 28), SR as u32 * 4, "bytes a second");
    let (pairs, odd) = bytes[44..].as_chunks::<2>();
    assert!(odd.is_empty(), "whole 16-bit samples");
    pairs.iter().map(|b| i16::from_le_bytes(*b)).collect()
}

/// Samples in and around -1..1, the same for a seed every time.
fn noise(seed: u32, n: usize) -> Vec<f32> {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(12_345);
    (0..n)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 8) as f32 / (1u32 << 24) as f32 * 3.0 - 1.5
        })
        .collect()
}

#[test]
fn a_file_reads_back_as_the_samples_given_within_half_a_step() {
    for seed in 0..8 {
        let t = Temp::new(&format!("round-{seed}"));
        let samples = noise(seed, 2 * (seed as usize * 37 + 1));
        write(&t.0, &samples).unwrap();
        let back = read(&t.0);
        assert_eq!(back.len(), samples.len());
        for (b, s) in back.iter().zip(&samples) {
            let want = s.clamp(-1.0, 1.0) * 32767.0;
            assert!(
                (f32::from(*b) - want).abs() <= 0.5,
                "{s} was written as {b}"
            );
        }
    }
}

#[test]
fn the_edges_of_the_range_and_what_is_past_them() {
    let t = Temp::new("edges");
    let given = [
        0.0,
        1.0,
        -1.0,
        7.5,
        -7.5,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ];
    write(&t.0, &given).unwrap();
    // Full scale is symmetric (-32767, never -32768), past it is held at
    // it, and what is not a number is silence.
    assert_eq!(
        read(&t.0),
        [0, 32767, -32767, 32767, -32767, 32767, -32767, 0]
    );
}

#[test]
fn no_samples_is_a_header_alone() {
    let t = Temp::new("empty");
    write(&t.0, &[]).unwrap();
    assert!(read(&t.0).is_empty());
    assert_eq!(std::fs::metadata(&t.0).unwrap().len(), 44);
}

#[test]
fn written_in_pieces_it_is_the_file_written_whole() {
    let samples = noise(99, 1000);
    let (whole, pieces) = (Temp::new("whole"), Temp::new("pieces"));
    write(&whole.0, &samples).unwrap();
    let mut w = Writer::create(&pieces.0).unwrap();
    let mut rest = &samples[..];
    for cut in [0, 1, 2, 333, 0, 500] {
        let (now, later) = rest.split_at(cut);
        w.push(now).unwrap();
        rest = later;
    }
    w.push(rest).unwrap();
    w.finish().unwrap();
    assert_eq!(
        std::fs::read(&whole.0).unwrap(),
        std::fs::read(&pieces.0).unwrap()
    );
}

#[test]
fn create_writes_over_a_file_and_create_new_leaves_it() {
    let t = Temp::new("over");
    write(&t.0, &[0.5; 64]).unwrap();
    let before = std::fs::read(&t.0).unwrap();
    let refused = Writer::create_new(&t.0).err().map(|e| e.kind());
    assert_eq!(refused, Some(io::ErrorKind::AlreadyExists));
    assert_eq!(
        std::fs::read(&t.0).unwrap(),
        before,
        "the file is untouched"
    );

    write(&t.0, &[0.25; 2]).unwrap();
    assert_eq!(read(&t.0).len(), 2, "create starts the file over");

    let fresh = Temp::new("fresh");
    let mut w = Writer::create_new(&fresh.0).unwrap();
    w.push(&[-0.5, 0.5]).unwrap();
    w.finish().unwrap();
    assert_eq!(read(&fresh.0).len(), 2);
}

#[test]
fn a_path_that_cannot_be_made_is_an_error() {
    let nowhere = std::env::temp_dir().join("play-wav-no-such-dir/x/y.wav");
    assert!(write(&nowhere, &[0.0; 2]).is_err());
    assert!(Writer::create_new(&nowhere).is_err());
}

#[test]
fn samples_past_what_a_wav_holds_are_refused_whole() {
    let t = Temp::new("long");
    let mut w = Writer::create(&t.0).unwrap();
    // As if the file were one sample short of full: no test writes 8 GB.
    w.samples = MAX_SAMPLES - 1;
    assert!(w.push(&[0.5, 0.5]).is_err(), "two more do not fit");
    assert_eq!(w.samples, MAX_SAMPLES - 1, "none of them was counted");
    w.push(&[0.5]).unwrap();
    assert_eq!(w.samples, MAX_SAMPLES);
    assert!(w.push(&[0.5]).is_err());
    w.push(&[]).unwrap();
    drop(w);
    // Only the one sample that fitted reached the file.
    assert_eq!(std::fs::metadata(&t.0).unwrap().len(), 44 + 2);
}

#[test]
fn the_fullest_header_still_fits_its_32_bit_sizes() {
    let h = header(MAX_SAMPLES);
    let data = u64::from(u32_at(&h, 40));
    assert_eq!(data, MAX_SAMPLES * 2);
    assert_eq!(u64::from(u32_at(&h, 4)), data + 36);
}

#[test]
fn odd_sample_count_is_refused_on_finish() {
    let t = Temp::new("odd");
    let mut w = Writer::create(&t.0).unwrap();
    w.push(&[0.25, -0.25, 0.5]).unwrap();
    assert_eq!(w.finish().unwrap_err().kind(), io::ErrorKind::InvalidInput);
}

/// Written whole, half a frame is refused before the file is touched:
/// none is made, and one already there keeps what it had.
#[test]
fn odd_samples_written_whole_leave_the_path_as_it_was() {
    let t = Temp::new("odd-whole");
    let err = write(&t.0, &[0.25, -0.25, 0.5]).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    assert!(!t.0.exists());
    write(&t.0, &[0.25; 4]).unwrap();
    let was = std::fs::read(&t.0).unwrap();
    assert!(write(&t.0, &[0.5]).is_err());
    assert_eq!(std::fs::read(&t.0).unwrap(), was);
}

/// A file filled to the last sample it holds is whole frames: it finishes.
#[test]
fn the_fullest_file_is_whole_frames() {
    assert!(whole(MAX_SAMPLES).is_ok());
    assert!(fits(MAX_SAMPLES).is_ok() && fits(MAX_SAMPLES + 1).is_err());
}

/// A WAV file's bytes: `samples` (interleaved) in format `tag` at
/// `bits`.
fn bytes_of(tag: u16, bits: u16, channels: u16, rate: u32, samples: &[f32]) -> Vec<u8> {
    let mut data = Vec::new();
    for s in samples {
        match (tag, bits) {
            (1, 16) => data.extend(((s * 32_767.0).round() as i16).to_le_bytes()),
            (1, 24) => data.extend(&((s * 8_388_607.0).round() as i32).to_le_bytes()[..3]),
            _ => data.extend(s.to_le_bytes()),
        }
    }
    let block = channels * bits / 8;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(tag.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * u32::from(block)).to_le_bytes());
    out.extend(block.to_le_bytes());
    out.extend(bits.to_le_bytes());
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

#[test]
fn a_file_of_each_format_is_read_as_stereo_and_a_broken_one_is_refused() {
    let ramp = [0.5f32, -0.25, 0.125, -1.0];
    // 16-bit and float stereo: the samples as written.
    let read = decode(&bytes_of(1, 16, 2, 44_100, &ramp)).unwrap();
    assert_eq!(read.len(), 4);
    for (r, s) in read.iter().zip(ramp) {
        assert!((r - s).abs() < 1.0 / 16_384.0, "{r} for {s}");
    }
    assert_eq!(decode(&bytes_of(3, 32, 2, 44_100, &ramp)).unwrap(), ramp);
    let read = decode(&bytes_of(1, 24, 2, 44_100, &ramp)).unwrap();
    assert!(read.iter().zip(ramp).all(|(r, s)| (r - s).abs() < 1e-6));
    // Mono: on both sides.
    let read = decode(&bytes_of(3, 32, 1, 44_100, &ramp)).unwrap();
    assert_eq!(read, [0.5, 0.5, -0.25, -0.25, 0.125, 0.125, -1.0, -1.0]);
    // Another rate: as long in seconds, and the same sound.
    let slow: Vec<f32> = (0..22_050).map(|i| i as f32 / 22_050.0).collect();
    let read = decode(&bytes_of(3, 32, 1, 22_050, &slow)).unwrap();
    assert_eq!(read.len(), 44_100 * 2);
    assert!((read[44_100] - 0.5).abs() < 1e-4, "{}", read[44_100]);
    // What is no file to play is refused in words, never a panic:
    // every cut of a good file, and each kind of nonsense.
    let good = bytes_of(1, 16, 2, 44_100, &ramp);
    for cut in 0..44 {
        assert!(decode(&good[..cut]).is_err(), "cut at {cut}");
    }
    for cut in 44..good.len() {
        let _ = decode(&good[..cut]);
    }
    assert!(decode(b"").is_err());
    assert!(decode(&[0xff; 4096]).is_err());
    assert!(decode(&bytes_of(1, 8, 2, 44_100, &ramp)).is_err());
    assert!(decode(&bytes_of(3, 32, 6, 44_100, &ramp)).is_err());
    assert!(decode(&bytes_of(3, 32, 2, 0, &ramp)).is_err());
    assert!(decode(&bytes_of(3, 32, 2, 44_100, &[f32::NAN, 0.0])).is_err());
    let mut huge = good.clone();
    huge[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode(&huge).is_err());
}

/// A file that lies about its rate asks for no memory and gives no empty
/// sound, and samples as far apart as an f32 goes stay numbers between
/// the two.
#[test]
fn a_rate_out_of_range_a_sound_too_short_and_the_widest_samples() {
    let ramp = [0.5f32, -0.25, 0.125, -1.0];
    // At 1 Hz each frame would be 44,100: refused before any is made.
    let slow = bytes_of(3, 32, 1, 1, &[0.25; 25_000]);
    assert!(decode(&slow).is_err_and(|e| e.contains("sample rate")));
    assert!(decode(&bytes_of(3, 32, 2, 7_999, &ramp)).is_err());
    assert!(decode(&bytes_of(3, 32, 2, 768_000, &[0.5, 0.5])).is_err());
    // One frame of the fastest file read is no frame here: no sound.
    let short = decode(&bytes_of(3, 32, 2, 384_000, &[0.5, 0.5]));
    assert_eq!(short, Err("it holds no sound".into()));
    assert_eq!(decode(&bytes_of(3, 32, 1, 8_000, &ramp)).unwrap().len(), 44);
    // Opposite ends of the range, brought to another rate.
    let wide: Vec<f32> = (0..64).map(|i| [3e38, -3e38][i % 2]).collect();
    for rate in [8_000, 22_050, 48_000, 96_000] {
        let read = decode(&bytes_of(3, 32, 1, rate, &wide)).unwrap();
        assert!(!read.is_empty());
        assert!(read.iter().all(|s| s.abs() <= 3e38), "at {rate}");
    }
}
