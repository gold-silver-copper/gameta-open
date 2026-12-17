//! A song's bass: its bank of sounds (four to six of [`BassKind`], each
//! with a timbre of its own) and what they play in the drops. A drop is
//! two halves; in each, two sounds trade short phrases (the call, then the
//! answer, as long as the style's [`Style::trade`]), the answer ending
//! differently every other time; every fourth bar the last beat is left
//! to the drums, every eighth a dive or stabs fill the last two beats.
//! The bar before the switch-up stops after its second beat; the second
//! half brings other sounds and new phrases. The second drop starts on the
//! first's theme, varied, and switches to a half of its own.

use super::styles::{Dice, Style};
use crate::voices::{BassKind, BassTone};

/// A note of a phrase: sixteenths from its start, sixteenths long, its
/// wobble rate (a place in [`crate::voices::RATES`]), semitones over the
/// chord's root, and how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub at: u32,
    pub len: u32,
    pub rate: u8,
    pub iv: i32,
    pub loud: f32,
}

/// One half of a drop: who calls, who answers, what each says.
#[derive(Clone, Debug, PartialEq)]
struct Half {
    call: usize,
    answer: usize,
    phrases: [Vec<Hit>; 2],
}

/// A note the bass plays in a bar: which sound of the bank, when (ticks
/// from the bar's start, in sixteenths), and whether it is the call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    pub sound: usize,
    pub hit: Hit,
    pub call: bool,
}

/// How a bar of a drop ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// As the phrase goes.
    Full,
    /// Its last beat left to a drum fill.
    Fill,
    /// Its last two beats a bigger fill: the bass dives or stabs into it.
    Big,
    /// It stops after its second beat (before the switch-up).
    Stop,
}

/// The bass of a song.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub bank: Vec<BassTone>,
    halves: [Half; 4],
    trade: u32,
    /// The sounds that fill: a dive (or the first sound), a stab.
    dive: usize,
    stab: usize,
}

/// A phrase `len` sixteenths long for `style`.
fn phrase(style: Style, d: &mut Dice, len: u32) -> Vec<Hit> {
    let (lens, rest): (&[u32], f32) = match style {
        Style::Riddim => (&[2, 3, 3, 4, 6], 0.3),
        Style::Brostep => (&[1, 2, 2, 3, 4], 0.12),
        Style::Melodic => (&[4, 6, 8, 8, 12, 16], 0.1),
        Style::Deep => (&[3, 6, 8, 12, 16], 0.4),
    };
    let ivs: &[i32] = match style {
        Style::Melodic => &[0, 0, 7, 12, 3, 5],
        Style::Deep => &[0, 0, 0, -2, 12, 7],
        _ => &[0, 0, 0, 12, 7, 3, 5, 10, -2, 1],
    };
    let mut hits = Vec::new();
    let mut s = 0;
    while s < len {
        let l = d.pick(lens, 4).min(len - s);
        // the phrase's first note always sounds
        if s == 0 || !d.chance(rest) {
            let rate = d.pick(style.rates(), 4);
            let iv = if s == 0 { 0 } else { d.pick(ivs, 0) };
            let loud = if s == 0 { 1.0 } else { d.range(0.8, 0.95) };
            hits.push(Hit { at: s, len: l, rate, iv, loud });
        }
        s += l;
    }
    hits
}

/// The answer to `call`: riddim's the same rhythm with other wobbles,
/// the others a phrase of their own half the time.
fn answer(style: Style, d: &mut Dice, call: &[Hit], len: u32) -> Vec<Hit> {
    if style == Style::Riddim || d.chance(0.4) {
        call.iter().map(|h| Hit { rate: d.pick(style.rates(), h.rate), iv: if h.at == 0 { 0 } else { d.pick(&[h.iv, h.iv, 12, 7], h.iv) }, ..*h }).collect()
    } else {
        phrase(style, d, len)
    }
}

impl Part {
    /// The bass of a `style` song from its own seed.
    pub fn new(style: Style, seed: u64) -> Part {
        let mut d = Dice(seed ^ 0xba55);
        let (always, may) = style.bank();
        let mut kinds: Vec<BassKind> = always.to_vec();
        while kinds.len() < style.bank_size() {
            if !d.chance(0.7) && kinds.len() >= 4 {
                break;
            }
            kinds.push(d.pick(may, BassKind::Wub));
        }
        let bank: Vec<BassTone> = kinds.iter().map(|&k| style.tone(k, &mut d)).collect();
        let n = bank.len().max(1);
        let trade = style.trade();
        let of = |k: BassKind, or: usize| kinds.iter().position(|&x| x == k).unwrap_or(or);
        let dive = of(BassKind::Dive, 0);
        let stab = of(BassKind::Crush, n.saturating_sub(1));
        // who calls and who answers in each half: A and B of the first
        // drop, A' and B' of the second (A' is A, varied)
        let pair = |d: &mut Dice, avoid: usize| {
            let mut a = (d.next() % n as u64) as usize;
            if a == avoid {
                a = (a + 1) % n;
            }
            let mut b = (d.next() % n as u64) as usize;
            if b == a {
                b = (b + 1 + (d.next() % (n as u64 - 1).max(1)) as usize) % n;
            }
            (a, b)
        };
        let (a1, a2) = (0, 1 % n);
        let (b1, b2) = pair(&mut d, a1);
        let (c1, c2) = pair(&mut d, b1);
        let call_a = phrase(style, &mut d, trade);
        let answer_a = answer(style, &mut d, &call_a, trade);
        let call_b = phrase(style, &mut d, trade);
        let answer_b = answer(style, &mut d, &call_b, trade);
        let varied: Vec<Hit> = answer_a.iter().map(|h| Hit { rate: d.pick(style.rates(), h.rate), ..*h }).collect();
        let call_c = phrase(style, &mut d, trade);
        let answer_c = answer(style, &mut d, &call_c, trade);
        let halves = [
            Half { call: a1, answer: a2, phrases: [call_a.clone(), answer_a] },
            Half { call: b1, answer: b2, phrases: [call_b, answer_b] },
            Half { call: a1, answer: c2.min(n - 1), phrases: [call_a, varied] },
            Half { call: c1, answer: if c2 == a1 { a2 } else { c2 }, phrases: [call_c, answer_c] },
        ];
        Part { bank, halves, trade, dive, stab }
    }

    /// The names of the bank's sounds, in order.
    pub fn names(&self) -> Vec<&'static str> {
        self.bank.iter().map(|t| t.kind.name()).collect()
    }

    /// What the bass plays in bar `k` of drop half `half` (0, 1: the first
    /// drop's; 2, 3: the second's), ending as `ending` says.
    pub fn bar(&self, half: usize, k: u32, ending: Ending) -> Vec<Played> {
        let Some(h) = self.halves.get(half.min(3)) else { return Vec::new() };
        let t = self.trade.max(1);
        let from = k * 16;
        let cut = match ending {
            Ending::Full => 16,
            Ending::Fill => 12,
            Ending::Big => 8,
            Ending::Stop => 8,
        };
        let mut out = Vec::new();
        for seg in from / t..=(from + 15) / t {
            let call = seg % 2 == 0;
            let sound = if call { h.call } else { h.answer };
            let Some(words) = h.phrases.get(usize::from(!call)) else { continue };
            for w in words {
                let p = seg * t + w.at;
                if p < from || p >= from + cut {
                    continue;
                }
                let at = p - from;
                let mut hit = Hit { at, len: w.len.min(cut - at).max(1), ..*w };
                // every other answer ends up an octave
                if !call && !(seg / 2).is_multiple_of(2) && w.at + w.len >= t {
                    hit.iv += 12;
                }
                out.push(Played { sound, hit, call });
            }
        }
        match ending {
            Ending::Big if half.is_multiple_of(2) => out.push(Played { sound: self.dive, hit: Hit { at: 8, len: 8, rate: 0, iv: 12, loud: 1.0 }, call: false }),
            Ending::Big => {
                for (i, at) in [8u32, 10, 11, 13, 14].into_iter().enumerate() {
                    out.push(Played { sound: self.stab, hit: Hit { at, len: 1, rate: 8, iv: if i % 2 == 0 { 12 } else { 0 }, loud: 0.95 }, call: false });
                }
            }
            _ => {}
        }
        out
    }
}
