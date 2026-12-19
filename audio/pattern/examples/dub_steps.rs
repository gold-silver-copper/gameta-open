//! Diagnose the most abrupt wub steps over one held note.
use pattern::draw::Takes;
use pattern::dubstep::{DubGroup, DubSettings, dubstep};
use pattern::lower::RATE;
use pattern::measure;
use pattern::score::{Part, Score, Wobble};
use pattern::time::Q;

fn control(
    s: &Score<DubGroup>,
    w: &Wobble,
    from: Q,
) -> Result<Score<DubGroup>, pattern::time::Refused> {
    let mut c = Score::new(s.chart.clone(), &[]);
    let mut w = w.clone();
    let len = s.chart.end.minus(from)?;
    w.notes = vec![pattern::form::Placed {
        at: from,
        len,
        v: pattern::score::Growled {
            pitch: pattern::score::Pitch::new(s.chart.key)?,
            vel: pattern::score::Vel::pct::<90>(),
            glide: None,
            gain: 0.0,
        },
    }];
    w.out = pattern::score::Out::Strip(pattern::score::Strip::plain(fx::desk::Track::LOW));
    c.wobble("control", &[], w)?;
    Ok(c)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rate = RATE as f32;
    for seed in 1..=6 {
        let s = dubstep(&Takes::of(seed), &DubSettings::default())?;
        let bpm = s.chart.bpm.get();
        let from = s.chart.sections.iter().find(|x| x.name == "build").ok_or("build")?.span.from();
        for (_, _, p) in s.parts() {
            let Part::Wobble(w) = p else { continue };
            let held = control(&s, w, from)?;
            let steps: Vec<_> = w.mouth.as_ref().ok_or("mouth")?.periods.windows(2)
                .filter_map(|pair| match pair {
                    [(_, a), (at, b)] if a != b && *at >= from => Some((*at, *a, *b)),
                    _ => None,
                }).collect();
            let frames: Vec<_> = steps.iter().map(|x| measure::frame(x.0.to_f64(), bpm, rate)).collect();
            let jumps = measure::jumps(&measure::render(&held, 1.0)?, rate, &frames);
            let mut found: Vec<_> = jumps.iter().zip(steps).collect();
            found.sort_by(|a,b| b.0.total_cmp(a.0));
            println!("seed {seed} key {} bpm {bpm}", s.chart.key);
            for (jump,(at,a,b)) in found.iter().take(5) {
                let name = s.chart.sections.iter().find(|x| x.span.holds(*at)).ok_or("where")?.name;
                println!("{name} {} {a:?} -> {b:?}: {jump:.2} dB", at.to_f64());
            }
        }
    }
    Ok(())
}
