//! WAV files: 16-bit stereo at [`SR`], written whole or as the samples
//! arrive. A file is the other place sound leaves the program. One made
//! elsewhere is read too ([`decode`]: PCM or float, mono or stereo, 8 to
//! 384 kHz), as stereo at [`SR`].

use crate::play::SR;
use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

/// The most samples one file holds: its sizes are 32-bit (about 6.7 hours of
/// stereo), and it holds whole frames.
const MAX_SAMPLES: u64 = (u32::MAX as u64 - 36) / 4 * 2;

/// Saves interleaved stereo samples in -1..1. Samples no file can hold
/// (too many, or half a frame) are refused before the file is made: what
/// was at `path` is left as it was.
pub fn write(path: &Path, samples: &[f32]) -> io::Result<()> {
    let total = samples.len() as u64;
    fits(total)?;
    whole(total)?;
    let mut w = Writer::create(path)?;
    w.push(samples)?;
    w.finish()
}

/// Saves interleaved stereo 32-bit float samples at [`SR`] without
/// clipping to -1..1.
pub fn write_f32(path: &Path, samples: &[f32]) -> io::Result<()> {
    let total = samples.len() as u64;
    if total > MAX_SAMPLES / 2 {
        return Err(io::Error::other("too many samples for a float WAV file"));
    }
    whole(total)?;
    let data = u32::try_from(total * 4).map_err(|_| io::Error::other("WAV too large"))?;
    let rate = SR as u32;
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    for field in [16u32, 0x0002_0003, rate, rate * 8, 0x0020_0008] {
        file.write_all(&field.to_le_bytes())?;
    }
    file.write_all(b"data")?;
    file.write_all(&data.to_le_bytes())?;
    for &s in samples {
        file.write_all(&s.to_le_bytes())?;
    }
    file.flush()
}

/// The 44-byte header of a file of `samples` samples (at most [`MAX_SAMPLES`]).
fn header(samples: u64) -> [u8; 44] {
    let rate = SR as u32;
    let data = u32::try_from(samples * 2).unwrap_or(u32::MAX - 36);
    let mut h = [0; 44];
    let fields: [&[u8]; 13] = [
        b"RIFF",
        &(36 + data).to_le_bytes(),
        b"WAVE",
        b"fmt ",
        &16u32.to_le_bytes(),
        &1u16.to_le_bytes(),
        &2u16.to_le_bytes(),
        &rate.to_le_bytes(),
        &(rate * 4).to_le_bytes(),
        &4u16.to_le_bytes(),
        &16u16.to_le_bytes(),
        b"data",
        &data.to_le_bytes(),
    ];
    let mut at = 0;
    for f in fields {
        if let Some(to) = h.get_mut(at..at + f.len()) {
            to.copy_from_slice(f);
        }
        at += f.len();
    }
    h
}

/// Refuses `total` samples as more than a file holds.
fn fits(total: u64) -> io::Result<()> {
    if total > MAX_SAMPLES {
        return Err(io::Error::other(format!(
            "{} seconds is too long for a WAV file",
            total / 2 / SR as u64
        )));
    }
    Ok(())
}

/// Refuses `total` samples that end in half a stereo frame.
fn whole(total: u64) -> io::Result<()> {
    if !total.is_multiple_of(2) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("stereo WAV needs whole frames, got {total} samples"),
        ));
    }
    Ok(())
}

/// A WAV file written as the samples arrive; its lengths are filled in by
/// [`Writer::finish`].
pub struct Writer {
    file: BufWriter<File>,
    samples: u64,
}

impl Writer {
    pub fn create(path: &Path) -> io::Result<Writer> {
        let mut file = BufWriter::new(File::create(path)?);
        file.write_all(&header(0))?;
        Ok(Writer { file, samples: 0 })
    }

    /// [`Writer::create`], but only where no file is: a file already at
    /// `path`, or made there by another at the same moment, is left as it
    /// is and this fails ([`io::ErrorKind::AlreadyExists`]).
    pub fn create_new(path: &Path) -> io::Result<Writer> {
        let file = File::options().write(true).create_new(true).open(path)?;
        let mut file = BufWriter::new(file);
        file.write_all(&header(0))?;
        Ok(Writer { file, samples: 0 })
    }

    /// Appends interleaved stereo samples in -1..1, each rounded to the
    /// nearest of the 65,536 steps. Samples that would make the file too
    /// long for a WAV are refused, and none of them is written.
    pub fn push(&mut self, samples: &[f32]) -> io::Result<()> {
        let total = self.samples + samples.len() as u64;
        fits(total)?;
        for s in samples {
            let s = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            self.file.write_all(&s.to_le_bytes())?;
        }
        self.samples = total;
        Ok(())
    }

    /// Fills in the lengths and closes the file. Refuses an odd sample
    /// count (incomplete stereo frame).
    pub fn finish(mut self) -> io::Result<()> {
        whole(self.samples)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header(self.samples))?;
        self.file.flush()
    }
}

/// The sample rates read, in Hz: outside them is no sound to play, and a
/// file that says so would be made many times its length (or nothing).
const RATES: std::ops::RangeInclusive<u32> = 8_000..=384_000;

/// The little-endian number in the `N` bytes of `bytes` from `at`.
fn le<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at.checked_add(N)?)?.try_into().ok()
}

/// A WAV file's `bytes` as interleaved stereo at [`SR`]: mono on
/// both sides, another rate brought to it by a line between each two
/// samples.
pub fn decode(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("not a RIFF/WAVE file".into());
    }
    // Its chunks: the format, then the sound.
    let (mut at, mut fmt, mut data) = (12usize, None, None);
    while let (Some(id), Some(size)) = (le::<4>(bytes, at), le::<4>(bytes, at.saturating_add(4))) {
        let from = at.saturating_add(8);
        let size = u32::from_le_bytes(size) as usize;
        // (A file written to a pipe says a length it never had: the sound
        // is then all that is left.)
        let upto = from.saturating_add(size).min(bytes.len());
        let body = bytes.get(from..upto).unwrap_or_default();
        match &id {
            b"fmt " => fmt = Some(body),
            b"data" if data.is_none() => data = Some(body),
            _ => {}
        }
        at = upto.saturating_add(size % 2);
    }
    let fmt = fmt.ok_or("it has no fmt chunk")?;
    let data = data.ok_or("it has no data chunk")?;
    let short = |at: usize| le::<2>(fmt, at).map(u16::from_le_bytes);
    let (Some(tag), Some(channels), Some(rate), Some(bits)) = (
        short(0),
        short(2),
        le::<4>(fmt, 4).map(u32::from_le_bytes),
        short(14),
    ) else {
        return Err("its fmt chunk is cut short".into());
    };
    // (WAVE_FORMAT_EXTENSIBLE names the format in its sub-format.)
    let tag = match tag {
        0xfffe => short(24).ok_or("its fmt chunk is cut short")?,
        tag => tag,
    };
    if !matches!((tag, bits), (1, 16 | 24 | 32) | (3, 32 | 64)) {
        return Err(format!(
            "format {tag} at {bits} bits is not read (16, 24 or 32-bit PCM, 32 or 64-bit float)"
        ));
    }
    if !(1..=2).contains(&channels) {
        return Err(format!("{channels} channels: mono or stereo is read"));
    }
    if !RATES.contains(&rate) {
        return Err(format!(
            "a sample rate of {rate}: {} to {} is read",
            RATES.start(),
            RATES.end()
        ));
    }
    let width = usize::from(bits / 8);
    let sample = |b: &[u8]| -> f32 {
        match (tag, b) {
            (1, &[a, b]) => f32::from(i16::from_le_bytes([a, b])) / 32_768.0,
            (1, &[a, b, c]) => (i32::from_le_bytes([0, a, b, c]) >> 8) as f32 / 8_388_608.0,
            (1, &[a, b, c, d]) => i32::from_le_bytes([a, b, c, d]) as f32 / 2_147_483_648.0,
            (_, &[a, b, c, d]) => f32::from_le_bytes([a, b, c, d]),
            (_, &[a, b, c, d, e, f, g, h]) => f64::from_le_bytes([a, b, c, d, e, f, g, h]) as f32,
            _ => f32::NAN,
        }
    };
    let mut frames: Vec<[f32; 2]> = Vec::new();
    for frame in data.chunks_exact(width * usize::from(channels)) {
        let mut sides = frame.chunks_exact(width).map(sample);
        let left = sides.next().unwrap_or(0.0);
        let right = sides.next().unwrap_or(left);
        if !left.is_finite() || !right.is_finite() {
            return Err("it holds a sample that is not a number".into());
        }
        frames.push([left, right]);
    }
    if frames.is_empty() {
        return Err("it holds no sound".into());
    }
    if rate as f32 == SR {
        return Ok(frames.into_iter().flatten().collect());
    }
    let step = f64::from(rate) / f64::from(SR);
    let count = (frames.len() as f64 / step).round();
    // (A few frames of a fast file come to none here.)
    if count < 1.0 {
        return Err("it holds no sound".into());
    }
    if count > (MAX_SAMPLES / 2) as f64 {
        return Err("it is too long".into());
    }
    let count = count as usize;
    let mut out = Vec::with_capacity(count.saturating_mul(2));
    for i in 0..count {
        let place = i as f64 * step;
        let (whole, part) = (place as usize, place.fract());
        let a = frames.get(whole).copied().unwrap_or_default();
        let b = frames.get(whole + 1).copied().unwrap_or(a);
        for (a, b) in a.into_iter().zip(b) {
            // (In f64: the two may be as far apart as an f32 goes.)
            let (a, b) = (f64::from(a), f64::from(b));
            let s = (a + (b - a) * part) as f32;
            if !s.is_finite() {
                return Err("it holds a sample that is not a number".into());
            }
            out.push(s);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
