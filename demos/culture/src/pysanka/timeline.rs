use crate::pysanka::{
    gfx::{FrameDesc, Settings},
    motifs, music,
};
use engine::{
    clock::Clock,
    gfx::{LogoU, PostU, Stage},
    hud::Hud,
    music::Levels,
};

const SCENES: [(u32, &str, &str); 5] = [
    (0, "I   PODIL", "THE WHITE SHELL"),
    (12, "II   ROZHA", "THE EIGHT RAYS"),
    (24, "III   DYE BATHS", "WAX AND WATER"),
    (40, "IV   SOROKOKLYN", "FORTY WEDGES"),
    (52, "V   MELTING THE WAX", "THE RETURN OF LIGHT"),
];
const BATHS: [&str; 6] = ["CHALK", "SAFFRON", "MADDER", "PINE", "WALNUT", "ENAMEL"];
pub fn scene_starts() -> Vec<f64> {
    SCENES
        .iter()
        .map(|(bar, ..)| f64::from(*bar) * engine::music::bar_seconds(music::BPM))
        .collect()
}

pub struct Explore {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    spin: bool,
    style: usize,
    bath: usize,
    melt: bool,
}
impl Explore {
    fn angle(&self, t: f32) -> f32 {
        self.yaw + if self.spin { 0.16 * t } else { 0. }
    }
}
impl engine::Explore for Explore {
    fn new(t: f32) -> Self {
        Self {
            yaw: -0.16 * t,
            pitch: 0.12,
            zoom: 1.,
            spin: true,
            style: 0,
            bath: 5,
            melt: true,
        }
    }
    fn key(&mut self, key: &str, t: f32) {
        match key {
            " " => {
                self.yaw = self.angle(t);
                self.spin = !self.spin;
                if self.spin {
                    self.yaw -= 0.16 * t;
                }
            }
            "b" | "B" => {
                self.bath = (self.bath + 1) % 6;
                self.melt = self.bath == 5;
            }
            "m" | "M" => self.melt = !self.melt,
            _ => {
                if let Ok(n @ 1..=4) = key.parse::<usize>() {
                    self.style = n - 1;
                }
            }
        }
    }
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 4. / h.max(1.);
        self.yaw += dx * k;
        self.pitch = (self.pitch + dy * k).clamp(-1.57, 1.57);
    }
    fn wheel(&mut self, steps: f32) {
        self.zoom = (self.zoom * 1.12_f32.powf(steps)).clamp(0.45, 2.8);
    }
}

fn ease(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

pub fn frame(
    clock: Clock,
    [w, h]: [u32; 2],
    levels: &Levels,
    explore: Option<&Explore>,
) -> FrameDesc {
    let t = clock.t as f32;
    let bar = clock.bar as f32;
    let mut glyphs = Vec::new();
    let mut hud = Hud::new(&mut glyphs, t, [w, h]);
    let u = hud.unit;
    let gold = [1., 0.55, 0.16, 0.95];
    let ivory = [1., 0.86, 0.61, 0.9];
    let mut logo = None;
    let mut fade = 1.;
    let bath;
    let melt;
    let mut write = 2.;
    let mut orbit = 0.;
    let (yaw, pitch, size, style) = if let Some(e) = explore {
        bath = e.bath.min(4) as f32;
        melt = f32::from(e.melt);
        let name = match e.style {
            0 => "LEMKO",
            1 => "BOYKO",
            2 => "HUTSUL",
            _ => "BEREHYNYA",
        };
        hud.text_at(name, 52. * u, 52. * u, 5., gold, -2., 0.2);
        hud.centred(
            "1-4 MOTIF   B BATH   M MELT   SPACE SPIN   R REPLAY",
            1010. * u,
            3.,
            ivory,
            -2.,
            0.1,
        );
        (e.angle(t), e.pitch, 0.61 * e.zoom, e.style)
    } else {
        let intro = ease(t / 2.) * (1. - ease((t - 5.) / 2.));
        fade = ease(t / 1.2) * ease((music::BARS as f32 - bar) * 2.);
        if intro > 0. {
            logo = Some(LogoU {
                a: [intro, clock.pulse, 0.11 * t.sin(), 1.48],
                b: [0.; 4],
            });
        }
        write = if bar < 12. {
            (bar - 2.) / 10.
        } else {
            // Each quarter begins a stroke; let its tail rest before the next.
            let beat = (bar - 12.) * 4.;
            1. + (beat.floor() + ease(beat.fract() * 1.6)) / 44.
        };
        bath = ((bar - 24.) / 4.).clamp(0., 4.);
        orbit = ease((bar - 40.) / 2.) * (1. - ease((bar - 50.) / 2.));
        melt = if bar < 52. {
            orbit
        } else {
            ease((bar - 53.) / 7.)
        };
        if let Some(&(_, title, subtitle)) = SCENES.iter().rev().find(|(b, ..)| bar >= *b as f32)
            && (7.0..180.).contains(&t)
        {
            hud.text_at(title, 55. * u, 57. * u, 4.3, gold, -2., 0.15);
            hud.text_at(subtitle, 55. * u, 107. * u, 2.8, ivory, -2., 0.12);
        }
        if t >= 180. {
            hud.centred(
                "THE SHELL REMEMBERS EVERY SPRING",
                930. * u,
                4.,
                gold,
                180.,
                0.18,
            );
            hud.centred(
                "FOR THE RUSYN HANDS OF THE CARPATHIANS",
                990. * u,
                3.,
                ivory,
                182.,
                0.12,
            );
        }
        let zoom = 0.62
            + 0.045 * (0.15 * t).sin()
            + 0.12 * ease((bar - 12.) / 3.) * ease((24. - bar) / 3.)
            - 0.34 * orbit
            - 0.14 * ease((t - 177.) / 3.);
        (t * 0.155, 0.21 * (0.17 * t).sin(), zoom, 0)
    };
    if explore.is_some() || (24.0..40.).contains(&bar) {
        let index = explore.map_or(bath.ceil() as usize, |e| e.bath);
        if let Some(name) = BATHS.get(index) {
            hud.right(name, 55. * u, 4., gold, -2.);
        }
    }
    let pulse = levels.iter().copied().fold(0., f32::max);
    let settings = Settings {
        orbit: [yaw, pitch, size, style as f32],
        work: [write, bath, melt, orbit],
        light: [pulse, motifs::HEIGHT, motifs::TAPER, motifs::PETALS as f32],
        dyes: motifs::dyes(bath.ceil() as usize),
    };
    FrameDesc {
        stage: Stage {
            clock,
            ..Stage::default()
        },
        settings,
        glyphs,
        logo,
        post: PostU {
            a: [fade, 0., 0.012, 0.],
            b: [t, 0.16, 0.52, 0.],
            c: [1. / w as f32, 1. / h as f32, 0., 0.],
            d: [0.; 4],
        },
    }
}

#[test]
fn scenes_tile_the_score() {
    use engine::music::Score;
    let starts = scene_starts();
    assert_eq!(starts.first(), Some(&0.));
    assert!(starts.windows(2).all(|s| s[0] < s[1]));
    let tempo = music::Music.tempo();
    let mut last = 0.;
    for i in 0..1920 {
        let f = frame(tempo.clock(i as f64 * 0.1), [640, 400], &[0.; 12], None);
        let b = f.settings.work[1];
        assert!(b >= last);
        last = b;
    }
    assert_eq!(last, 4.);
    assert!(starts.last().unwrap() < &engine::music::length(&music::Music));
}

#[test]
fn explore_preserves_orientation_and_cycles_baths() {
    use engine::Explore as _;
    let mut e = Explore::new(22.);
    let heading = e.angle(25.);
    e.key(" ", 25.);
    assert!((e.angle(36.) - heading).abs() < 1e-5);
    e.drag(30., 20., 400.);
    assert!(e.angle(36.) > heading);
    let dragged = e.angle(36.);
    e.key(" ", 36.);
    assert!((e.angle(36.) - dragged).abs() < 1e-5 && e.angle(37.) > dragged);
    e.wheel(1.);
    assert!(e.zoom > 1.);
    for bath in 0..6 {
        e.key("b", 37.);
        assert_eq!(e.bath, bath);
        assert_eq!(e.melt, bath == 5);
    }
    e.key("m", 38.);
    assert!(!e.melt);
    for (i, key) in ["1", "2", "3", "4"].iter().enumerate() {
        e.key(key, 38.);
        assert_eq!(e.style, i);
    }
}
