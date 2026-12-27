use compose::{
    pattern::tower::genre::Sound,
    vau::{
        self,
        music::What,
        play::{self, Instrument},
        turned,
    },
};
use std::collections::BTreeSet;
use synth::{
    fx,
    instruments::{node, words},
    song::Kind,
};
fn ports<K: Kind>(name: &str) {
    for (how, ps) in [("port", K::PORTS), ("planned", K::PLANNED)] {
        for p in ps {
            eprintln!(
                "PORT\t{name}\t{how}\t{}\t{}\t{:?}\t{:?}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                p.name,
                p.unit,
                p.scope,
                p.rate,
                p.read,
                p.lo,
                p.least,
                p.hi,
                p.default,
                p.word,
                words::says(p),
                p.habit
            );
        }
    }
}
fn family(i: Instrument) -> &'static str {
    match i {
        Instrument::Kit(_) => "Kit",
        Instrument::Gabber(_) => "Gabber",
        Instrument::Brass(_) => "Brass",
        Instrument::Noise => "Riser",
        Instrument::Deck => "Deck",
        Instrument::Sound(s) => match s {
            Sound::Kit(_) => "Kit",
            Sound::Reel(..) => "Kit",
            Sound::Wub(_) | Sound::Formant(..) => "Wobble",
            // (With no amp after it there is nothing to drive it into.)
            Sound::Guitar(_) => "Guitar",
            Sound::Cloud(_) => "Pad",
            Sound::Violin | Sound::Viola | Sound::Cello | Sound::Upright | Sound::BowedLow => {
                "CellistPart"
            }
            Sound::Lute(_) => "Lutes",
            Sound::Bars(_) => "Bars",
            Sound::Harpsichord => "Harpsichord",
            Sound::Clavinet => "Clavinet",
            Sound::Tines(_) => "Tines",
            Sound::Choir(_) => "Choirs",
            Sound::Tone(_) => "Band",
            Sound::Eight(_) => "Eights",
            Sound::Grand => "Grand",
            Sound::Pipes => "Pipes",
            Sound::PipePad => "PipePads",
            Sound::Wheels => "Tonewheels",
            Sound::Acid => "AcidSynth",
            Sound::SawPad | Sound::SawLead => "Supersaws",
            Sound::Koto | Sound::Hand(_) => "Hands",
            Sound::Wood(_) => "Woodwind",
            Sound::Sitar | Sound::Pluck => "FmSynth",
        },
    }
}
fn main() {
    ports::<node::AcidSynth>("AcidSynth");
    ports::<node::Band>("Band");
    ports::<node::Bars>("Bars");
    ports::<node::Brass>("Brass");
    ports::<node::CellistPart>("CellistPart");
    ports::<node::Cello>("Cello");
    ports::<node::Chip>("Chip");
    ports::<node::ChipDrums>("ChipDrums");
    ports::<node::Choirs>("Choirs");
    ports::<node::Clavinet>("Clavinet");
    ports::<node::Eights>("Eights");
    ports::<node::FmSynth>("FmSynth");
    ports::<node::Gabber>("Gabber");
    ports::<node::Grand>("Grand");
    ports::<node::Guitar>("Guitar");
    ports::<node::Hands>("Hands");
    ports::<node::Harpsichord>("Harpsichord");
    ports::<node::Kit>("Kit");
    ports::<node::Lutes>("Lutes");
    ports::<node::Machine>("Machine");
    ports::<node::ModelKit>("ModelKit");
    ports::<node::Modelled>("Modelled");
    ports::<node::Pad>("Pad");
    ports::<node::PipePads>("PipePads");
    ports::<node::PipePedal>("PipePedal");
    ports::<node::Pipes>("Pipes");
    ports::<node::Riser>("Riser");
    ports::<node::Supersaws>("Supersaws");
    ports::<node::Tines>("Tines");
    ports::<node::Tonewheels>("Tonewheels");
    ports::<node::WaveSynth>("WaveSynth");
    ports::<node::Wobble>("Wobble");
    ports::<node::Woodwind>("Woodwind");
    ports::<fx::Fx<fx::Amp>>("fx.Amp");
    ports::<fx::Fx<fx::Band>>("fx.Band");
    ports::<fx::Fx<fx::BandPass>>("fx.BandPass");
    ports::<fx::Fx<fx::Chorus>>("fx.Chorus");
    ports::<fx::Fx<fx::Compressor>>("fx.Compressor");
    ports::<fx::Fx<fx::Crush>>("fx.Crush");
    ports::<fx::Fx<fx::Drive>>("fx.Drive");
    ports::<fx::Fx<fx::DriveDry>>("fx.DriveDry");
    ports::<fx::Fx<fx::Ducker>>("fx.Ducker");
    ports::<fx::Fx<fx::Dust>>("fx.Dust");
    ports::<fx::Fx<fx::Echo>>("fx.Echo");
    ports::<fx::Fx<fx::Ensemble>>("fx.Ensemble");
    ports::<fx::Fx<fx::Filter>>("fx.Filter");
    ports::<fx::Fx<fx::Follower>>("fx.Follower");
    ports::<fx::Fx<fx::Gate>>("fx.Gate");
    ports::<fx::Fx<fx::HighPass>>("fx.HighPass");
    ports::<fx::Fx<fx::Ladder>>("fx.Ladder");
    ports::<fx::Fx<fx::Limiter>>("fx.Limiter");
    ports::<fx::Fx<fx::LowPass>>("fx.LowPass");
    ports::<fx::Fx<fx::Master>>("fx.Master");
    ports::<fx::Fx<fx::Phaser>>("fx.Phaser");
    ports::<fx::Fx<fx::Rig>>("fx.Rig");
    ports::<fx::Fx<fx::Room>>("fx.Room");
    ports::<fx::Fx<fx::Send>>("fx.Send");
    ports::<fx::Fx<fx::StereoDrive>>("fx.StereoDrive");
    ports::<fx::Fx<fx::StereoDriveDry>>("fx.StereoDriveDry");
    ports::<fx::Fx<fx::StereoRig>>("fx.StereoRig");
    ports::<fx::Fx<fx::Tape>>("fx.Tape");
    ports::<fx::Fx<fx::Utility>>("fx.Utility");
    ports::<fx::Fx<fx::Width>>("fx.Width");
    ports::<fx::Fx<fx::WidthDry>>("fx.WidthDry");
    ports::<fx::stage::Stage>("fx.Stage");
    ports::<synth::tape::Deck>("tape.Deck");
    for r in node::catalogue() {
        eprintln!(
            "CAT\t{}\t{}\t{}\t{}",
            r.name(),
            r.kind(),
            r.shape(),
            r.hits().join(",")
        );
    }
    let mut names = play::instruments();
    names.push("futuregarage-bass".into());
    names.extend(
        node::guitar::PLAYED
            .iter()
            .map(|p| p.name.replace(' ', "-")),
    );
    names.sort();
    names.dedup();
    for name in names {
        if let Some((i, _)) = play::instrument(&name) {
            let v = turned::knobs(i)
                .iter()
                .map(|k| k.word)
                .collect::<Vec<_>>()
                .join(",");
            eprintln!("ROW\t{}\t{name}\t{v}", family(i));
        }
    }
    let mut uses = BTreeSet::new();
    for g in vau::GENRES {
        for n in 0..100 {
            let page = vau::page(g, n).unwrap();
            let song = vau::song("page", &page, vau::shelf).unwrap();
            for p in &song.players {
                let f = family(p.instrument);
                let mut used = |w: &str, how: &str| {
                    uses.insert(format!("USED\t{f}\t{w}\t{how}\t{g}"));
                };
                used("-", "hired");
                for (word, _) in &p.turned {
                    used(word, "setting");
                }
                for e in song
                    .music
                    .events
                    .iter()
                    .filter(|e| e.part.as_ref() == Some(&p.name))
                {
                    match &e.what {
                        What::Turn { word, .. } => used(word, "shape"),
                        What::Note {
                            marks: Some(ms), ..
                        } => {
                            for m in ms.iter() {
                                used(&m.word, "mark");
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    for r in uses {
        eprintln!("{r}");
    }
}
