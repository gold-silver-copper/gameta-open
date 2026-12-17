//! Scene 00 (titel): Leibniz's binary (1703). A 64-bit register counts up,
//! slowly at first (1, 10, 11, 100 ...) and then exponentially faster; the
//! field of lamps is its history, the newest value in the bottom row and
//! each row above it the register a twentieth of a second earlier, so the
//! carries draw their ruler pattern down the field and the frontier of the
//! highest bit runs to the left. A bit that flips faster than the eye can
//! follow glows at its true time average, half. Then each lamp settles, in
//! a wave from the high bits to the low, onto seven numbers whose binary
//! digits spell MATHEMATIK.
//!
//! data: the lamps' brightness, ROWS x COLS (row 0 the top, column 0 the
//! highest bit), and from TITLE_AT 1 for each lamp of the title.
//! metrics: loss how far the field is from the title (the mean difference
//! of each lamp from its final state), accuracy how far the construction
//! has come, step the bits in use, event a pulse on each new bit (and on
//! each column settling), extra [bits as a real number, the count's log10,
//! settled fraction, 0].

pub const COLS: usize = 64;
pub const ROWS: usize = 40;
pub const TITLE_AT: usize = ROWS * COLS;
pub const FAST_AT: usize = 2 * ROWS * COLS;
/// Where the title's seven rows and 59 columns sit in the field.
pub const TITLE_ROW: usize = 16;
pub const TITLE_COL: usize = 2;
/// Seconds of history between one row and the next.
const DT: f64 = 0.05;

/// The 5x7 letters of the title, a row a byte (bit 4 the left column).
fn letter(c: char) -> [u8; 7] {
    match c {
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        _ => [0; 7],
    }
}

/// The title as seven 64-bit numbers: bit 63 is column 0.
pub fn title_rows() -> [u64; 7] {
    let mut rows = [0u64; 7];
    for (li, c) in "MATHEMATIK".chars().enumerate() {
        for (r, bits) in letter(c).iter().enumerate() {
            for b in 0..5 {
                if bits >> (4 - b) & 1 == 1 {
                    let col = TITLE_COL + li * 6 + b;
                    if let Some(row) = rows.get_mut(r) {
                        *row |= 1u64 << (63 - col);
                    }
                }
            }
        }
    }
    rows
}

/// Bits in use at film second `u` (the film's clock scaled to 16 s): one
/// count every quarter second for two seconds, then faster and faster.
fn bits(u: f64) -> f64 {
    let slow = (1.0 + 4.0 * u.max(0.0)).log2();
    let fast = if u > 2.0 { 1.03 * (u - 2.0) * (u - 2.0) } else { 0.0 };
    slow + fast
}

/// How fast the bits in use grow, bits a second.
fn bits_rate(u: f64) -> f64 {
    4.0 / ((1.0 + 4.0 * u.max(0.0)) * std::f64::consts::LN_2) + if u > 2.0 { 2.06 * (u - 2.0) } else { 0.0 }
}

/// The highest the exponential count goes (bits), and when it gets there:
/// from then on it counts on at that speed, round and round the register.
const TOP: f64 = 63.9;
fn top_time() -> f64 {
    let (mut lo, mut hi) = (2.0, 16.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if bits(mid) < TOP { lo = mid } else { hi = mid }
    }
    lo
}

/// The register's value at film second `u`, and how fast it counts there.
pub fn count(u: f64) -> (u64, f64) {
    let uc = top_time();
    if u < uc {
        let e = bits(u);
        let n = 2f64.powf(e);
        return ((n - 1.0).floor().max(0.0) as u64, n * std::f64::consts::LN_2 * bits_rate(u));
    }
    let n = 2f64.powf(TOP);
    let rate = n * std::f64::consts::LN_2 * bits_rate(uc);
    let base = (n - 1.0) as u64;
    (base.wrapping_add(((rate * (u - uc)) % 1.8446744073709552e19) as u64), rate)
}

/// splitmix64's finaliser.
fn mix(x: u64) -> u64 {
    let x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// When lamp (row, col) settles onto the title: a wave from the left with
/// a little scatter.
fn settle(row: usize, col: usize) -> f64 {
    let h = ((row * 131 + col * 977) as u32).wrapping_mul(2654435761) >> 8;
    9.4 + 2.9 * col as f64 / 63.0 + 0.5 * (h as f64 / 16777216.0)
}

pub struct Binary {
    u: f64,
    title: [u64; 7],
    lamps: Vec<f32>,
    /// How fast each lamp flips, log scale 0..1.
    fast: Vec<f32>,
}

impl Binary {
    fn fresh() -> Binary {
        Binary { u: 0.0, title: title_rows(), lamps: vec![0.0; ROWS * COLS], fast: vec![0.0; ROWS * COLS] }
    }

    fn target(&self, row: usize, col: usize) -> f32 {
        match row.checked_sub(TITLE_ROW).and_then(|r| self.title.get(r)) {
            Some(bits) => (bits >> (63 - col) & 1) as f32,
            None => 0.0,
        }
    }

    fn update(&mut self) {
        let u = self.u;
        for row in 0..ROWS {
            // the bottom row is now; each row up, DT earlier
            let at = u - (ROWS - 1 - row) as f64 * DT;
            let (n, rate) = count(at);
            // a double holds 53 bits: below them the count's digits are
            // whatever they are at that instant (they turn over millions of
            // times a second), drawn from the instant itself
            let top = 64 - n.leading_zeros() as i32;
            let n = if top > 52 {
                let mask = (1u64 << (top - 52)) - 1;
                let tick = (at * 1e5) as u64;
                (n & !mask) | (mix(tick) & mask)
            } else {
                n
            };
            for col in 0..COLS {
                let bit = 63 - col;
                let on = (n >> bit & 1) as f32;
                // a bit flipping faster than ~6 Hz shows its average
                let flips = rate / 2f64.powi(bit as i32 + 1);
                let blur = ((flips - 3.0) / 9.0).clamp(0.0, 1.0) as f32;
                // (still sparkling a little with the true bit)
                let live = on + (0.5 - on) * blur * 0.72;
                let s = ((u - settle(row, col)) / 0.35).clamp(0.0, 1.0) as f32;
                let goal = self.target(row, col);
                let v = live + (goal - live) * s;
                if let Some(l) = self.lamps.get_mut(row * COLS + col) {
                    *l = v;
                }
                if let Some(f) = self.fast.get_mut(row * COLS + col) {
                    // how fast, on a log scale: 1 Hz .. 2^30 Hz
                    *f = (flips.max(1.0).log2() / 30.0).clamp(0.0, 1.0) as f32 * (1.0 - s);
                }
            }
        }
    }

    fn settled(&self) -> f32 {
        let mut n = 0;
        for row in 0..ROWS {
            for col in 0..COLS {
                if self.u >= settle(row, col) + 0.35 {
                    n += 1;
                }
            }
        }
        n as f32 / (ROWS * COLS) as f32
    }
}

impl super::Sim for Binary {
    fn step_to(&mut self, t: f32, len: f32) {
        let u = t as f64 * 16.0 / len.max(1.0) as f64;
        if u < self.u {
            *self = Binary::fresh();
        }
        self.u = u;
        self.update();
    }

    fn data(&self, out: &mut [f32]) {
        for (o, l) in out.iter_mut().zip(&self.lamps) {
            *o = *l;
        }
        for (o, f) in out.iter_mut().skip(FAST_AT).zip(&self.fast) {
            *o = *f;
        }
        for row in 0..ROWS {
            for col in 0..COLS {
                if let Some(o) = out.get_mut(TITLE_AT + row * COLS + col) {
                    *o = self.target(row, col);
                }
            }
        }
    }

    fn metrics(&self) -> super::Metrics {
        let mut diff = 0.0;
        for row in 0..ROWS {
            for col in 0..COLS {
                diff += (self.lamps.get(row * COLS + col).copied().unwrap_or(0.0) - self.target(row, col)).abs();
            }
        }
        let e = bits(self.u).min(TOP) as f32;
        let settled = self.settled();
        // each new bit is an event; while settling, each column that lands
        let pulse_bit = (1.0 - e.fract()).powi(6) * if e < 63.5 { 1.0 } else { 0.0 };
        let wave = ((self.u - 9.4) / 2.9 * 63.0) as f32;
        let pulse_col = if (0.0..64.0).contains(&wave) { (1.0 - wave.fract()).powi(3) } else { 0.0 };
        super::Metrics {
            loss: diff / (ROWS * COLS) as f32,
            accuracy: 0.6 * (e / 64.0).min(1.0) + 0.4 * settled,
            step: e.floor() + 1.0,
            event: pulse_bit.max(pulse_col),
            extra: [e, (count(self.u).0 as f32 + 1.0).log10(), settled, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Binary::fresh())
}

/// This scene runs on the CPU only (no GPU Compute).
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn the_lamps_count_in_binary_and_settle_on_the_title() {
        let mut a = Binary::fresh();
        // A slow moment: the bottom row is the count, in positional binary.
        a.step_to(1.2, 16.0);
        let n = count(1.2).0;
        assert_eq!(n, 4, "4 t at 1.2 s");
        let bottom: u64 = (0..COLS).fold(0, |acc, col| acc << 1 | (a.lamps[(ROWS - 1) * COLS + col] > 0.5) as u64);
        assert_eq!(bottom, 0b100);
        let early = a.metrics();
        // The count only grows, and the bits in use with it.
        let mut last = 0;
        for k in 0..95 {
            let c = count(k as f64 * 0.1).0;
            assert!(c >= last);
            last = c;
        }
        assert!(last > 1 << 60, "{last}");
        a.step_to(15.9, 16.0);
        let end = a.metrics();
        assert!(end.loss < 1e-6 && early.loss > 0.01, "{} {}", early.loss, end.loss);
        assert!(end.accuracy > 0.99);
        // At the end the title's rows read as the font's letters.
        let rows = title_rows();
        for (r, bits) in rows.iter().enumerate() {
            let lit: u64 = (0..COLS).fold(0, |acc, col| acc << 1 | (a.lamps[(TITLE_ROW + r) * COLS + col] > 0.5) as u64);
            assert_eq!(lit, *bits);
        }
        // "M" begins with a lamp on its top left and the gap after it is dark.
        assert_eq!(rows[0] >> (63 - TITLE_COL) & 1, 1);
        assert_eq!(rows[0] >> (63 - TITLE_COL - 5) & 1, 0);
        // Deterministic, and stepping back starts over.
        let mut b = Binary::fresh();
        b.step_to(7.0, 16.0);
        b.step_to(15.9, 16.0);
        assert_eq!(b.metrics(), end);
        b.step_to(1.2, 16.0);
        assert_eq!(b.metrics(), early);
    }
}
