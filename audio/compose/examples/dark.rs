//! How dark: of 40 songs of each style.
use compose::vau::{self, Sound};
use compose::vau::music::What;
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (first, styles) = (a[0].parse::<u64>().unwrap(), &a[1..]);
    for style in styles {
        let (mut b2, mut third, mut songs) = (0, 0, 0);
        let (mut pitch, mut notes, mut bars, mut hats, mut hat_bars) = (0.0, 0usize, 0usize, 0usize, 0usize);
        let (mut both, mut kicks, mut lens) = (0, 0, 0.0);
        let mut modes: BTreeMap<String, usize> = BTreeMap::new();
        let (mut roots, mut one) = (0usize, 0usize);
        let (mut rub, mut asked, mut maj7, mut sev, mut stood) = (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut any: BTreeMap<String, (usize, usize)> = BTreeMap::new(); // ANY
        let mut heard = (0usize, 0usize);
        let mut schemes: BTreeMap<String, usize> = BTreeMap::new(); // SCHEMES
        let mut long: Vec<usize> = Vec::new();
        let mut forms: BTreeMap<String, usize> = BTreeMap::new();
        let mut bands: BTreeMap<String, usize> = BTreeMap::new();
        let mut voices = 0usize;
        let mut bpms = Vec::new();
        let mut held = (0.0f64, 0.0f64);
        let mut tens = Vec::new();
        for n in first..first + 40 {
            let p = match vau::styled("trap", style, n) { Ok(p) => p, Err(e) => { println!("REFUSED {style} {n} {}", e.chars().take(300).collect::<String>()); continue } };
            let s = vau::song("page", &p.page, vau::shelf).unwrap();
            songs += 1;
            *forms.entry(s.music.events.iter().filter_map(|e| match &e.what { What::Section { role, .. } => Some(format!("{role}{}", e.len.to_f64())), _ => None }).collect::<Vec<_>>().join(" ")).or_default() += 1;
            {
                let pl = p.page.split("(players").nth(1).unwrap_or("").to_owned();
                let of = |w: &str| pl.split(&format!("({w} ")).nth(1).and_then(|x| x.split_whitespace().next()).unwrap_or("").to_owned();
                *bands.entry(["lead", "other", "held", "keys"].map(|w| of(w)).join("+")).or_default() += 1;
            }
            long.push(p.page.lines().count());
            for e in s.music.events.iter().filter(|e| e.part.as_deref() == Some("low808")) {
                if let What::Note { pitch, bend, .. } = e.what {
                    if pitch < 24.0 {
                        let c = s.music.events.iter().find_map(|g| match &g.what { What::Stands(c) if g.at <= e.at && e.at.to_f64() < g.at.to_f64() + g.len.to_f64() => Some((c.root, c.tones)), _ => None });
                        println!("TOOLOW {style} {n} key {} {:?} bar {:.2} pitch {pitch} bend {bend} chord {c:?}", s.key, s.mode, e.at.to_f64());
                    }
                }
            }
            {
                let m = p.page.split_whitespace().collect::<Vec<_>>().join(" ");
                let m = m.split("(phrase motif (seq ").nth(1).unwrap_or("").split("(phrase ").next().unwrap_or("").to_owned();
                let mut seen: Vec<String> = Vec::new();
                let s: String = m.split("(tune ").skip(1).map(|b| {
                    let r: String = b.split('(').skip(1).map(|n| { let w: Vec<&str> = n.trim_end_matches([' ', ')']).split(' ').collect(); format!("{}{} ", if w[0] == "-" { "-" } else { "n" }, w.get(1).unwrap_or(&"1")) }).collect();
                    let at = seen.iter().position(|x| *x == r).unwrap_or_else(|| { seen.push(r); seen.len() - 1 });
                    (b'A' + at as u8) as char
                }).collect();
                *schemes.entry(s).or_default() += 1;
            }
            bpms.push(s.bpm);
            let players = p.page.split("(players").nth(1).unwrap_or("").to_owned();
            voices += usize::from(["dark-choir", "monks", "chant", "choir-pads", "witch-voice", " choir "].iter().any(|v| players.split("(section").next().unwrap().contains(v)));
            {
                let mut low: Vec<(f64, f64)> = s.music.events.iter().filter(|e| e.part.as_deref() == Some("low808") && matches!(e.what, What::Note { .. })).map(|e| (e.at.to_f64(), e.len.to_f64())).collect();
                low.sort_by(|a, b| a.0.total_cmp(&b.0));
                for w in low.windows(2) { let gap = w[1].0 - w[0].0; if gap <= 1.01 { held.0 += w[0].1.min(gap); held.1 += gap; } }
            }
            let mut ground = Vec::new();
            for e in &s.music.events {
                if let What::Stands(c) = &e.what {
                    let (a, b) = (e.at.to_f64(), e.at.to_f64() + e.len.to_f64());
                    let has = |k: i32| c.tones >> (c.root + k).rem_euclid(12) & 1 == 1;
                    stood += 1;
                    sev += usize::from(has(10) || has(11));
                    maj7 += usize::from(has(4) && has(11));
                    ground.push((a, b, c.tones));
                }
            }
            // Against what sounds: the hook and every other player.
            let sound: Vec<(f64, f64, i32, &str)> = s.music.events.iter().filter_map(|e| match e.what { What::Note { pitch, .. } => Some((e.at.to_f64(), e.at.to_f64() + e.len.to_f64(), pitch.round() as i32, e.part.as_deref().unwrap_or(""))), _ => None }).collect();
            for l in sound.iter().filter(|l| l.3 == "lead") {
                let mut k = (l.0 * 2.0 - 0.001).ceil();
                while k / 2.0 < l.1 - 0.03 {
                    let t = k / 2.0;
                    heard.1 += 1;
                    heard.0 += usize::from(sound.iter().any(|o| o.3 != "lead" && o.3 != "toll" && o.0 <= t + 0.001 && t + 0.001 < o.1 - 0.02 && matches!((o.2 - l.2).rem_euclid(12), 1 | 11)));
                    k += 1.0;
                }
            }
            for e in &s.music.events {
                let What::Note { pitch, .. } = e.what else { continue };
                let who = e.part.as_deref().unwrap_or("").to_owned();
                if !["lead", "other", "keys", "held", "low808", "toll"].contains(&who.as_str()) { continue }
                let (a, b) = (e.at.to_f64(), e.at.to_f64() + e.len.to_f64());
                let mut k = (a * 2.0 - 0.001).ceil();
                while k / 2.0 < b - 0.03 {
                    let t = k / 2.0;
                    if let Some(g) = ground.iter().find(|g| g.0 <= t + 0.001 && t + 0.001 < g.1) {
                        let on = |d: i32| g.2 >> (pitch.round() as i32 + d).rem_euclid(12) & 1 == 1;
                        let off = usize::from(!on(0) && (on(1) || on(-1)));
                        let x = any.entry(who.clone()).or_default(); x.0 += off; x.1 += 1;
                        if who == "lead" { asked += 1; rub += off; }
                    }
                    k += 1.0;
                }
            }
            let way = p.page.split_whitespace().collect::<Vec<_>>().join(" ").split("(phrase way (chords ").nth(1).map(|x| x.split("))").next().unwrap_or("").to_owned()).unwrap_or_default();
            let set: std::collections::BTreeSet<String> = way.split('(').filter_map(|c| c.split_whitespace().next()).map(str::to_owned).collect();
            if set.len() <= 2 { let m = p.page.split("(phrase motif ").nth(1).unwrap().split("(phrase ").next().unwrap().replace('\n', " "); println!("FEW {n} {:?} {way} | {m}", s.mode); }
            roots += set.len(); one += usize::from(set.len() <= 2);
            let steps = s.mode.steps();
            b2 += usize::from(steps.contains(&1));
            third += usize::from(steps.contains(&4));
            *modes.entry(format!("{:?}", s.mode)).or_default() += 1;
            let mut sung: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
            let mut top: BTreeMap<i64, f64> = BTreeMap::new();
            let mut hatted: BTreeMap<i64, usize> = BTreeMap::new();
            let bar_s = 240.0 / f64::from(s.bpm);
            for b in &p.beats {
                match b.what {
                    Sound::Note(x) if b.who == "lead" => {
                        let t = top.entry((b.at * 96.0).round() as i64).or_insert(0.0);
                        *t = t.max(f64::from(x));
                    }
                    _ if b.who == "hats" => *hatted.entry(b.at.floor() as i64).or_default() += 1,
                    _ => {}
                }
            }
            for (t, x) in top { sung.entry(t / 96).or_default().push(x); }
            pitch += sung.values().flatten().sum::<f64>();
            notes += sung.values().map(Vec::len).sum::<usize>();
            bars += sung.len();
            hats += hatted.values().sum::<usize>();
            hat_bars += hatted.len();
            let at = |who: &str, kick: bool| -> Vec<f64> { p.beats.iter().filter(|b| b.who == who && (b.what == Sound::Kick) == kick).map(|b| b.at).collect() };
            let (k, l) = (at("kick", true), at("low808", false));
            kicks += k.len();
            both += k.iter().filter(|x| l.iter().any(|y| (**x - y).abs() < 0.02)).count();
            lens += s.music.len.0.to_f64() * bar_s;
            let mut who: Vec<String> = p.beats.iter().filter(|b| b.at * bar_s < 10.0).map(|b| b.who.to_string()).collect();
            who.sort(); who.dedup(); tens.push(who.join("+"));
        }
        let f = |a: usize, b: usize| a as f64 / b.max(1) as f64;
        println!("DARK {style}: {songs} songs; flat second {:.0} %, major third {:.0} %, {modes:?}; hook mean pitch {:.1}, {:.1} notes a bar sung; hats {:.1} a bar; kick with the 808 {:.0} %; {:.0} s", 100.0 * f(b2, songs), 100.0 * f(third, songs), pitch / notes.max(1) as f64, f(notes, bars), f(hats, hat_bars), 100.0 * f(both, kicks), lens / songs.max(1) as f64);
        bpms.sort_unstable();
        println!("DARK   {} to {} bpm, half under {}; a voice in {voices} of {songs}; the 808 rings {:.0} % of the way to its next note", bpms[0], bpms[bpms.len() - 1], bpms[bpms.len() / 2], 100.0 * held.0 / held.1.max(0.01));
        println!("DARK   on beats 1 and 3 a semitone off the chord {:.1} %; sevenths {:.0} %, major sevenths {:.0} %", 100.0 * f(rub, asked), 100.0 * f(sev, stood), 100.0 * f(maj7, stood));
        println!("DARK   the hook a semitone from a note that sounds, on beats 1 and 3: {:.1} %", 100.0 * f(heard.0, heard.1));
        println!("DARK   the same for everybody: {}", any.iter().map(|(w, x)| format!("{w} {:.1} %", 100.0 * f(x.0, x.1))).collect::<Vec<_>>().join(", "));
        println!("DARK   rhythm schemes: {} in {songs}: {schemes:?}", schemes.len());
        long.sort_unstable();
        println!("DARK   page lines: {} to {}, half under {}", long[0], long[long.len() - 1], long[long.len() / 2]);
        println!("DARK   song forms: {} different, the commonest {}; bands: {} different, the commonest {}", forms.len(), forms.values().max().unwrap_or(&0), bands.len(), bands.values().max().unwrap_or(&0));
        println!("DARK   chords: {:.1} different of the first eight, {one} songs with two or fewer", f(roots, songs));
        let mut t: BTreeMap<String, usize> = BTreeMap::new();
        for x in tens { *t.entry(x).or_default() += 1; }
        println!("DARK   first ten seconds: {t:?}");
    }
}
