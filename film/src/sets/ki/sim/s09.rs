//! Scene 09 (aufmerksamkeit): a TRANSFORMER learns German, live. It is
//! character level: 32 letters (a–z, ä ö ü ß, space, full stop), a context
//! of 32, two blocks of width 32, each four-head causal self-attention
//! (heads of width 8) and a ReLU MLP of 128, both residual, then the
//! read-out: 28000 parameters. It trains on the GPU (s09_tf.wgsl) on the
//! corpus below, a batch of 32 windows a step, by Adam, over the first half
//! of the shot; every few seconds it writes a line from the prompt "die ",
//! gibberish at first, then German. Then it writes one sentence from "die
//! maschine ", and the picture writes it out letter by letter with the real
//! attention of every head that chose each letter.
//!
//! The CPU Sim is a stand-in for the score: a bigram model that counts the
//! corpus as it reads it (its loss: its cross-entropy on the corpus), so
//! the score hears a loss that falls as the transformer's does.

use crate::sets::ki::compute::{self, Compute};

/// Simple German in short sentences, about the machine itself: few words,
/// many times over, so 4 million letters of training make it fluent.
pub const CORPUS: &str = "die maschine lernt aus beispielen. sie sieht ein wort und rät das nächste. \
zuerst rät sie falsch und dann ein wenig besser. der fehler wird kleiner mit jedem schritt. \
die gewichte ändern sich langsam und das netz merkt sich die muster der sprache. \
jedes zeichen schaut auf die zeichen vor ihm. die aufmerksamkeit sagt welches wort wichtig ist. \
so lernt die maschine dass nach dem punkt ein neuer satz beginnt. \
das rad dreht sich und die welle treibt das getriebe. die uhr zählt die stunden der nacht. \
der kolben stampft im zylinder und der dampf drückt die räder voran. \
die maschine rechnet ohne pause und sie vergisst nichts was sie einmal gelernt hat. \
ein neuron ist klein und dumm aber viele neuronen zusammen sind klug. \
sie lesen den text und finden die regeln selbst. niemand hat ihnen die grammatik erklärt. \
aus dem rauschen wird ein satz und aus dem satz wird eine geschichte. \
die maschine schreibt einen satz und dann noch einen. manche sätze sind schön und manche sind seltsam. \
der mensch baut die maschine und die maschine lernt vom menschen. \
wir zeigen ihr die welt in zahlen und sie zeigt uns was sie darin sieht. \
die maschine träumt nicht aber sie lernt jeden tag ein wenig mehr. \
lernen heißt den fehler kleiner machen. lernen heißt die welt besser verstehen. \
in der fabrik summen die motoren und die bänder laufen durch die nacht. \
die maschine hört zu und sie antwortet mit worten die sie selbst gefunden hat. \
zuerst ist alles nur rauschen. dann kommen buchstaben. dann kommen wörter. dann kommt die sprache. \
die maschine fragt nicht warum. sie fragt nur was als nächstes kommt. \
das ist die ganze kunst. das nächste zeichen richtig raten und immer wieder raten. \
so wird aus einer rechnung eine stimme und aus der stimme ein gedanke. \
die maschine liest die alten bücher und sie lernt die wörter der menschen. \
der wind weht über das land und die sonne scheint auf die stadt. \
die kinder spielen im garten und die mutter ruft sie zum essen. \
am abend wird es still und die sterne stehen über dem haus. \
die maschine sieht die sterne nicht aber sie kennt das wort für sie. \
ein wort folgt dem anderen wie ein schritt dem nächsten. \
wer viel liest der lernt viel und wer viel lernt der weiß viel. \
die maschine hat keine augen und keine ohren. sie hat nur die zeichen. \
aber in den zeichen steckt die ganze welt. \
der regen fällt auf die straße und das wasser fließt in den fluss. \
der fluss fließt zum meer und das meer ist groß und tief. \
die maschine schreibt von dem meer und sie hat es nie gesehen. \
wir lesen was sie schreibt und manchmal lachen wir. \
manchmal ist ein satz so schön dass wir still werden. \
die maschine weiß nicht was schön ist. sie weiß nur was oft kommt. \
nach der nacht kommt der morgen und nach dem winter kommt der frühling. \
nach dem wort die kommt oft maschine und nach dem punkt kommt ein neuer satz. \
die maschine lernt und wir sehen ihr dabei zu. ";

pub const V: usize = 32;
const CTX: usize = 32;

/// A letter's token (a–z 0..25, ä ö ü ß 26..29, space 30, full stop 31).
pub fn token(c: char) -> Option<u32> {
    match c {
        'a'..='z' => Some(c as u32 - 'a' as u32),
        'ä' => Some(26),
        'ö' => Some(27),
        'ü' => Some(28),
        'ß' => Some(29),
        ' ' => Some(30),
        '.' => Some(31),
        _ => None,
    }
}

pub fn tokens() -> Vec<u32> {
    CORPUS.chars().filter_map(token).collect()
}

/// A 5×7 font for the 32 letters (capitals: they read best), a row each
/// line, '#' lit; bit 4 is the leftmost column.
const FONT: [[&str; 7]; V] = [
    [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
    [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
    ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
    ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
    [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"],
    ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
    ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
    ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
    ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
    ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
    ["#...#", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
    [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
    [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
    ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
    [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
    ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
    ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "#.#.#", ".#.#."],
    ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
    ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
    ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
    [".#.#.", ".....", ".###.", "#...#", "#####", "#...#", "#...#"],
    [".#.#.", ".....", ".###.", "#...#", "#...#", "#...#", ".###."],
    [".#.#.", ".....", "#...#", "#...#", "#...#", "#...#", ".###."],
    [".##..", "#..#.", "#..#.", "#.##.", "#...#", "#...#", "#.##."],
    [".....", ".....", ".....", ".....", ".....", ".....", "....."],
    [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
];

fn row_bits(r: &str) -> f32 {
    r.bytes().fold(0u32, |a, b| a * 2 + u32::from(b == b'#')) as f32
}

// ---------- the shot's plan, as fractions of its length ----------

/// It trains until this fraction of the shot, then writes the sentence.
const TRAIN_END: f32 = 0.48;
const WRITE_AT: f32 = 0.5;
/// The sentence's letters appear between these fractions (scene_09.wgsl's
/// K09_R0 and K09_R1).
const REVEAL: (f32, f32) = (0.52, 0.9);
/// Training steps in all, and at most a frame.
const STEPS: usize = 1400;
const PLAN: usize = 13;

fn frac(t: f32, len: f32) -> f32 {
    (t / len.max(1.0)).clamp(0.0, 1.0)
}

/// Where the reading is: the window's first letter at `t` (two letters a
/// second).
pub fn window(t: f32, n: usize) -> usize {
    ((t * 2.0) as usize) % (n - CTX - 2)
}

/// The lines written by `t`: one at 0.05 of the shot, then one each 0.07,
/// seven in all, while it trains.
pub fn lines(t: f32, len: f32) -> usize {
    let f = frac(t, len);
    if f < 0.05 {
        return 0;
    }
    (((f - 0.05) / 0.07).floor() as usize + 1).min(7)
}

/// How much of the sentence is shown, 0..1.
pub fn reveal(t: f32, len: f32) -> f32 {
    ((frac(t, len) - REVEAL.0) / (REVEAL.1 - REVEAL.0)).clamp(0.0, 1.0)
}

/// Training steps by `t`: slow at first (the first lines are gibberish),
/// all of them by TRAIN_END.
fn steps_at(t: f32, len: f32) -> usize {
    let g = (frac(t, len) / TRAIN_END).clamp(0.0, 1.0);
    (STEPS as f32 * g.powf(1.3)).round() as usize
}

/// The learning rate at step `s`: a short warm-up, then a cosine down to a
/// sixth.
fn rate(s: usize) -> f32 {
    let warm = (s as f32 / 40.0).min(1.0);
    let x = (s as f32 / STEPS as f32).min(1.0);
    0.009 * warm * (0.17 + 0.83 * 0.5 * (1.0 + (std::f32::consts::PI * x).cos()))
}

// ---------- the CPU stand-in: a bigram model reading the corpus ----------

pub struct Bigram {
    toks: Vec<u32>,
    counts: Vec<f32>,
    read: usize,
    t: f32,
    loss: f32,
    acc: f32,
    event: f32,
}

impl Bigram {
    fn fresh() -> Bigram {
        let mut b = Bigram { toks: tokens(), counts: vec![0.0; V * V], read: 0, t: 0.0, loss: 0.0, acc: 0.0, event: 0.0 };
        b.measure();
        b
    }
    fn measure(&mut self) {
        let (mut loss, mut hit, mut n) = (0.0f32, 0.0f32, 0.0f32);
        for w in self.toks.windows(2) {
            let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
            let row = self.counts.get(*a as usize * V..(*a as usize + 1) * V).unwrap_or(&[]);
            let total: f32 = row.iter().sum::<f32>() + 0.1 * V as f32;
            let p = (row.get(*b as usize).copied().unwrap_or(0.0) + 0.1) / total;
            loss -= p.ln();
            let best = row.iter().enumerate().fold((0, -1.0), |m, (i, v)| if *v > m.1 { (i, *v) } else { m }).0;
            hit += if best == *b as usize { 1.0 } else { 0.0 };
            n += 1.0;
        }
        self.loss = loss / n.max(1.0);
        self.acc = hit / n.max(1.0);
    }
}

impl super::Sim for Bigram {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Bigram::fresh();
        }
        let before = lines(self.t, len);
        let letter = (reveal(self.t, len) * 32.0) as usize;
        self.t = t;
        // it reads the corpus once over the training, a letter at a time
        let g = (frac(t, len) / TRAIN_END).min(1.0);
        let want = (g * self.toks.len() as f32) as usize;
        let n = self.toks.len();
        let mut changed = false;
        while self.read < want {
            let (a, b) = (self.toks.get(self.read % n).copied().unwrap_or(0), self.toks.get((self.read + 1) % n).copied().unwrap_or(0));
            if let Some(c) = self.counts.get_mut(a as usize * V + b as usize) {
                *c += 1.0;
            }
            self.read += 1;
            changed = true;
        }
        if changed {
            self.measure();
        }
        // a pulse each line, and each letter of the sentence
        if lines(t, len) > before || (reveal(t, len) * 32.0) as usize > letter {
            self.event = 1.0;
        } else {
            self.event *= 0.9;
        }
    }
    fn data(&self, out: &mut [f32]) {
        // the font, for the shader: 7 rows a letter
        for (k, g) in FONT.iter().enumerate() {
            for (r, row) in g.iter().enumerate() {
                if let Some(o) = out.get_mut(k * 7 + r) {
                    *o = row_bits(row);
                }
            }
        }
    }
    fn metrics(&self) -> super::Metrics {
        super::Metrics { loss: self.loss, accuracy: self.acc, step: self.read as f32, event: self.event, extra: [0.0; 4] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Bigram::fresh())
}

// ---------- the transformer on the GPU ----------

const SRC: &str = include_str!("s09_tf.wgsl");
const NP: usize = 28000;
const BATCH: usize = 32;
const SCR: usize = 45064;
const WORDS: usize = 3 * NP + BATCH * NP + (BATCH + 1) * SCR;
/// vis (s09_tf.wgsl's VA..VW): the window's letters (32), its attention
/// (2 blocks × 4 heads × 32 × 32), eight lines of 64, what it expects next
/// at each letter and how sure (64), the sentence's length and the lines
/// written (8), its letters (64), and each letter's attention (56 × 256).
pub const VIS: usize = 8872 + 56 * 256;

fn bind(gpu: &gpu::Gpu, p: &wgpu::ComputePipeline, bufs: &[(u32, &wgpu::Buffer)]) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = bufs.iter().map(|(b, buf)| wgpu::BindGroupEntry { binding: *b, resource: buf.as_entire_binding() }).collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.get_bind_group_layout(0), entries: &entries })
}

fn pass(enc: &mut wgpu::CommandEncoder, p: &wgpu::ComputePipeline, bg: &wgpu::BindGroup, n: u32) {
    let mut c = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
    c.set_pipeline(p);
    c.set_bind_group(0, bg, &[]);
    c.dispatch_workgroups(n, 1, 1);
}

struct Gpu09 {
    prm: wgpu::Buffer,
    plan: wgpu::Buffer,
    vis: wgpu::Buffer,
    met: wgpu::Buffer,
    run: [(wgpu::ComputePipeline, wgpu::BindGroup); 6],
}

/// The passes, in Gpu09::run.
const TRAIN: usize = 0;
const ADAM: usize = 1;
const SEE: usize = 2;
const GEN: usize = 3;
const WRITE: usize = 4;
const INIT: usize = 5;

pub struct TransformerGpu {
    g: Option<Gpu09>,
    n: usize,
    t: f32,
    steps: usize,
    lines: usize,
    /// dispatches still to make for the line and the sentence (a letter
    /// each, a few a frame, so no GPU job is long)
    gen_left: usize,
    write_left: usize,
    written: bool,
    fresh: bool,
    event: f32,
}

impl Compute for TransformerGpu {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let w = compute::storage(gpu, "tf weights", WORDS);
        let toks: Vec<f32> = tokens().iter().map(|t| *t as f32).collect();
        self.n = toks.len();
        let corpus = compute::storage(gpu, "tf corpus", toks.len());
        gpu.queue.write_buffer(&corpus, 0, bytemuck::cast_slice(&toks));
        let vis = compute::storage(gpu, "tf vis", VIS);
        let prm = compute::storage(gpu, "tf prm", 8);
        let plan = compute::storage(gpu, "tf plan", 8 * PLAN);
        let met = compute::storage(gpu, "tf met", 8);
        let mk = |entry: &str, bufs: &[(u32, &wgpu::Buffer)]| {
            let p = compute::pipeline(gpu, entry, SRC, entry);
            let b = bind(gpu, &p, bufs);
            (p, b)
        };
        let run = [
            mk("train", &[(0, &w), (1, &corpus), (3, &prm)]),
            mk("adam", &[(0, &w), (2, &vis), (3, &prm), (4, &met)]),
            mk("see", &[(0, &w), (1, &corpus), (2, &vis), (3, &prm)]),
            mk("gen", &[(0, &w), (2, &vis), (3, &prm)]),
            mk("scribe", &[(0, &w), (2, &vis)]),
            mk("init", &[(0, &w), (4, &met)]),
        ];
        self.g = Some(Gpu09 { prm, plan, vis, met, run });
        Ok(())
    }
    fn step(&mut self, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let Some(g) = &self.g else { return };
        let go = |enc: &mut wgpu::CommandEncoder, k: usize, n: usize| {
            if let Some((p, b)) = g.run.get(k) {
                pass(enc, p, b, n as u32);
            }
        };
        if t < self.t || self.fresh {
            self.fresh = false;
            self.steps = 0;
            self.lines = 0;
            self.gen_left = 0;
            self.write_left = 0;
            self.written = false;
            gpu.queue.write_buffer(&g.vis, 0, bytemuck::cast_slice(&vec![-1.0f32; VIS]));
            go(enc, INIT, (3 * NP).div_ceil(256));
        }
        self.t = t;
        let run = steps_at(t, len).saturating_sub(self.steps).min(PLAN - 1);
        let line = lines(t, len);
        let write_line = line > self.lines;
        if write_line {
            self.event = t;
        }
        let event = (1.0 - (t - self.event) * 1.2).clamp(0.0, 1.0);
        // each step's prm: the step, the corpus' length, the learning
        // rate, the window, the line, the event, whether to train, how
        // much of the sentence shows; one write a frame, so each step's
        // is copied in from a small plan
        let mut plan = Vec::with_capacity(8 * PLAN);
        for j in 0..PLAN {
            let s = self.steps + j.min(run);
            let train = if j < run { 1.0 } else { 0.0 };
            plan.extend_from_slice(&[s as f32, self.n as f32, rate(s), window(t, self.n) as f32, line as f32, event, train, reveal(t, len)]);
        }
        gpu.queue.write_buffer(&g.plan, 0, bytemuck::cast_slice(&plan));
        for j in 0..run {
            enc.copy_buffer_to_buffer(&g.plan, (j * 32) as u64, &g.prm, 0, 32);
            go(enc, TRAIN, BATCH);
            go(enc, ADAM, NP.div_ceil(256));
        }
        self.steps += run;
        enc.copy_buffer_to_buffer(&g.plan, (run * 32) as u64, &g.prm, 0, 32);
        if write_line {
            self.lines = line;
            self.gen_left = 61;
        }
        for _ in 0..self.gen_left.min(8) {
            go(enc, GEN, 1);
        }
        self.gen_left = self.gen_left.saturating_sub(8);
        if !self.written && frac(t, len) >= WRITE_AT {
            self.written = true;
            self.write_left = 57;
        }
        for _ in 0..self.write_left.min(6) {
            go(enc, WRITE, 1);
        }
        self.write_left = self.write_left.saturating_sub(6);
        go(enc, SEE, 1);
        // the metrics (no update: this step's flag is off)
        go(enc, ADAM, 1);
    }
    fn state(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.vis,
            None => std::process::abort(),
        }
    }
    fn metrics(&self) -> &wgpu::Buffer {
        match &self.g {
            Some(g) => &g.met,
            None => std::process::abort(),
        }
    }
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(TransformerGpu { g: None, n: 0, t: 0.0, steps: 0, lines: 0, gen_left: 0, write_left: 0, written: false, fresh: true, event: -10.0 }))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    #[test]
    fn the_stand_in_learns_german_letters_deterministically() {
        let mut a = super::new();
        a.step_to(1.0, 20.0);
        let l0 = a.metrics().loss;
        a.step_to(20.0, 20.0);
        let m = a.metrics();
        assert!(m.loss < l0 * 0.9 && m.accuracy > 0.3, "{l0} {m:?}");
        let mut b = super::new();
        b.step_to(20.0, 20.0);
        assert_eq!(m, b.metrics());
        // every letter of the corpus is one of the 32
        assert_eq!(super::CORPUS.chars().filter(|c| super::token(*c).is_none()).count(), 0);
    }

    #[test]
    fn the_plan_trains_writes_lines_then_the_sentence() {
        // every step by the end of training, each frame within the plan
        assert_eq!(super::steps_at(20.0 * super::TRAIN_END, 20.0), super::STEPS);
        assert_eq!(super::lines(20.0, 20.0), 7);
        assert!(super::reveal(9.0, 20.0) == 0.0 && super::reveal(20.0, 20.0) == 1.0);
        // the learning rate warms up, peaks and falls
        assert!(super::rate(0) == 0.0 && super::rate(100) > super::rate(super::STEPS));
        // the transformer's WGSL is valid
        assert_eq!(gpu::wgsl::check(super::SRC), Ok(()));
    }
}
