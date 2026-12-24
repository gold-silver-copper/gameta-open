//! breakcore-a's writer and vau's, the same numbers, measured side by side.
//! versus GENRE FROM TO RENDER : scores of FROM..=TO, sound of the first RENDER.
use compose::pattern::lane::Gesture;
use compose::pattern::score::{Part, Role, Score};
use compose::pattern::{self, Genre, measure};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

fn between<'a>(t: &'a str, a: &str, b: char) -> Vec<&'a str> {
    t.match_indices(a).filter_map(|(i, _)| t[i + a.len()..].split(b).next()).collect()
}
#[derive(Default, Clone)]
struct Read { bpm: f64, bars: f64, form: String, names: BTreeSet<String>, decks: usize, takes: BTreeSet<String>, tonal: usize,
    kinds: BTreeMap<String, usize>, perbar: f64, fresh: f64, nested: usize, said: usize, style: String, notes: BTreeMap<String, f64> }
fn kind(g: &Gesture) -> String { format!("{g:?}").split([' ', '{', '(']).next().unwrap_or("").to_string() }
fn read(s: &Score) -> Read {
    let mut r = Read { bpm: s.chart.bpm.get(), bars: s.chart.end.to_f64(), ..Read::default() };
    let hard: Vec<(f64, f64)> = s.chart.sections.iter().filter(|x| x.role == Role::Hard).map(|x| (x.span.from().to_f64(), x.span.to().to_f64())).collect();
    let in_hard = |t: f64| hard.iter().any(|h| t >= h.0 && t < h.1);
    let hardbars: f64 = hard.iter().map(|h| h.1 - h.0).sum();
    for x in &s.chart.sections { let _ = write!(r.form, "{:?}{} ", x.role, x.span.len().unwrap().to_f64()); }
    let mut n = 0;
    for m in s.moves() { *r.kinds.entry(kind(&m.what)).or_default() += 1; if in_hard(m.span.from().to_f64()) { n += 1; } }
    r.perbar = f64::from(n) / hardbars.max(1.0);
    r.said = s.said().len();
    r.style = s.drawn().iter().filter(|d| d.0 == "world" || d.0 == "style").map(|d| d.1.clone()).collect::<Vec<_>>().join("/");
    let (mut seen, mut all, mut new) = (BTreeSet::new(), 0, 0);
    for (name, p) in s.parts() {
        let t = format!("{p:?}");
        let head = &t[..t.len().min(6000)];
        let which = between(head, "name: \"", '"').first().map_or_else(|| t.split([' ', '{', '(']).nth(1).unwrap_or("?").to_string(), |x| x.to_string());
        if let Part::Tape { tape, .. } = p {
            r.decks += 1;
            r.takes.insert(format!("{:?}", tape.take.marks));
            if tape.take.marks.iter().any(|m| format!("{:?}", m.1) == "Tone") { r.tonal += 1; }
            for c in &tape.phrases {
                if !in_hard(c.at.to_f64()) { continue; }
                all += 1;
                if seen.insert(format!("{} {:?} {:?}", name, c.ground, c.plays)) { new += 1; }
                r.nested += c.plays.iter().filter(|p| p.edits.len() > 1).count();
            }
            r.names.insert(format!("tape:{which}"));
        } else {
            if let Part::Voiced { voice, .. } = p { r.notes.insert(name.to_string(), voice.placed().len() as f64 / r.bars.max(1.0)); }
            r.names.insert(which);
        }
    }
    r.fresh = f64::from(new) / f64::from(all.max(1));
    r
}
fn med(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v.get(v.len() / 2).copied().unwrap_or(f64::NAN) }
fn sound(tag: &str, s: &Score) -> Result<String, String> {
    let audio = measure::render(s, 4.0).map_err(|e| e.0)?;
    let rate = pattern::lower::RATE as f32; let bpm = s.chart.bpm.get();
    let of = |want: &[Role]| -> Vec<f64> { s.chart.sections.iter().filter(|x| want.contains(&x.role)).map(|x| f64::from(measure::loudness(&audio, rate, bpm, (x.span.from().to_f64(), x.span.to().to_f64())))).filter(|v| v.is_finite()).collect() };
    let mono: Vec<f32> = audio.chunks(2).map(|f| 0.5 * f.iter().sum::<f32>()).collect();
    let mut bands = [0f64; 6]; let edge = [20.0, 60.0, 120.0, 400.0, 2000.0, 6000.0, 16000.0]; let n = 8192;
    dsp::measure::spectra(&mono, n, n, |p| for (k, v) in p.iter().enumerate() { let f = k as f32 * rate / n as f32; for b in 0..6 { if f >= edge[b] && f < edge[b + 1] { bands[b] += f64::from(*v); } } });
    let sum: f64 = bands.iter().sum();
    let b: Vec<String> = bands.iter().map(|x| format!("{:.1}", 10.0 * (x / sum).max(1e-9).log10())).collect();
    let lufs = dsp::measure::loudness(&audio, rate); let tp = 20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10();
    let mut rises = vec![]; for w in s.chart.sections.windows(2) { if w[1].role == Role::Hard && w[0].role != Role::Hard {
        let l = |x: &pattern::score::Section, a: f64, z: f64| f64::from(measure::loudness(&audio, rate, bpm, (a.max(x.span.from().to_f64()), z.min(x.span.to().to_f64()))));
        let at = w[1].span.from().to_f64(); let d = l(&w[1], at, at + 4.0) - l(&w[0], at - 4.0, at); if d.is_finite() { rises.push(d); } } }
    let wide = dsp::measure::side_over_mid(&audio, rate, 300.0).unwrap_or(f32::NAN);
    let path = std::path::PathBuf::from(format!("{tag}.wav"));
    let mut w = synth::play::wav::Writer::create_new(&path).map_err(|e| e.to_string())?;
    w.push(&audio).and_then(|()| w.finish()).map_err(|e| e.to_string())?;
    Ok(format!("{tag:<14} {:5.0} s {lufs:6.1} LUFS {tp:5.1} dBTP  hard {:6.1} quiet {:6.1} drop {:5.1}  side/mid {wide:5.1}  20-60-120-400-2k-6k-16k {}", audio.len() as f32 / 2.0 / rate, med(of(&[Role::Hard])), med(of(&[Role::Quiet, Role::Open])), med(rises), b.join(" ")))
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let genre = a[0].replace('-', " "); let (from, to, render): (u64, u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
    let g = Genre::named(&genre).unwrap();
    let old = |n| pattern::write(g, n).map_err(|e| e.0);
    let new = |n| compose::vau::piece(&genre, n).map(|p| p.score);
    for (side, f) in [("breakcore-a", &old as &(dyn Fn(u64) -> Result<Score, String> + Sync)), ("vau", &new)] {
        let mut all = vec![]; let mut bad = 0;
        for n in from..=to { match f(n) { Ok(s) => { let r = read(&s); if n < from + 4 { println!("{side} {n} [{}] {} bpm {} bars: {}\n   {:?}\n   moves {:?} takes {} fresh {:.2}", r.style, r.bpm, r.bars, r.form, r.names, r.kinds, r.takes.len(), r.fresh); } all.push(r); } Err(e) => { bad += 1; println!("{side} {n} REFUSED {e}"); } } }
        let m = |k: &dyn Fn(&Read) -> f64| med(all.iter().map(k).collect());
        let set = |k: &dyn Fn(&Read) -> String| all.iter().map(k).collect::<BTreeSet<_>>().len();
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new(); let mut names = BTreeSet::new();
        for r in &all { for k in r.kinds.keys() { *kinds.entry(k.clone()).or_default() += 1; } names.extend(r.names.iter().cloned()); }
        println!("\n== {side}: {} songs, {bad} refused\n  bpm {:.0}..{:.0} median {:.0} | bars median {:.0} | forms distinct {} | styles {}", all.len(), all.iter().map(|r| r.bpm).fold(1e9, f64::min), all.iter().map(|r| r.bpm).fold(0.0, f64::max), m(&|r| r.bpm), m(&|r| r.bars), set(&|r| r.form.clone()), set(&|r| r.style.clone()));
        println!("  decks {:.0} takes {:.0} tonal tapes in {} songs | moves a hard bar {:.2} | kinds a song {:.0} | plays with two edits {:.0} | hard bars of tape not heard before {:.2} | handovers said {:.0}", m(&|r| r.decks as f64), m(&|r| r.takes.len() as f64), all.iter().filter(|r| r.tonal > 0).count(), m(&|r| r.perbar), m(&|r| r.kinds.len() as f64), m(&|r| r.nested as f64), m(&|r| r.fresh), m(&|r| r.said as f64));
        println!("  kinds in how many songs {kinds:?}\n  instruments {}: {names:?}\n", names.len());
    }
    let jobs: Vec<(String, u64, bool)> = (from..from + render).flat_map(|n| [(format!("a-{}-{n}", genre.replace(' ', "-")), n, false), (format!("v-{}-{n}", genre.replace(' ', "-")), n, true)]).collect();
    let next = std::sync::Mutex::new(jobs.into_iter()); let lines = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop { let Some((tag, n, v)) = next.lock().unwrap().next() else { break }; let r = if v { new(n) } else { old(n) }.and_then(|s| sound(&tag, &s)); lines.lock().unwrap().push(r.unwrap_or_else(|e| format!("{tag} {e}"))); }); });
    let mut l = lines.into_inner().unwrap(); l.sort(); println!("{}", l.join("\n"));
}
