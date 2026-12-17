//! The GPU side: every layer of the geographic scene, and the UI pass over
//! the finished frame.

use crate::layers;
use crate::ui::{Paint, Ui};
use engine::geo::lines::{self, Polylines};
use engine::geo::points::{Points, Pulses};
use engine::geo::s2::Streamed;
use engine::geo::shapes::{Areas, Volumes};
use engine::geo::sky::Sky;
use engine::geo::surface::{Ramp, Surface};
use engine::geo::wind::Wind;
use engine::geo::{GeoFrame, GeoLayer, GeoScene, Meta};
use engine::gfx::{self, Glyph, Gpu, PostU, Stage, Views};

pub struct SkyScene {
    pub geo: GeoScene,
    pub ui: Ui,
    dt: f32,
    /// The layers whose data could not be downloaded yet: built and added
    /// when it arrives ([`fetched_layer`]).
    pub missing: Vec<&'static str>,
}

/// The layers built from downloaded data (the rest need none), in the
/// order they are tried.
pub const FETCHED: [&str; 8] = [
    "imagery", "stars", "relief", "night", "terrain", "coast", "borders", "rivers",
];

/// One of [`FETCHED`] built (downloading its data first if it is not in
/// the cache).
pub fn fetched_layer(
    gpu: &Gpu,
    g: &engine::geo::GeoGpu,
    id: &str,
    epoch: f64,
) -> Result<Box<dyn GeoLayer>, String> {
    Ok(match id {
        "imagery" => Box::new(Surface::imagery(gpu, g)?),
        "stars" => Box::new(Sky::new(gpu, g, epoch)?),
        "relief" => Box::new(Surface::relief(gpu, g)?),
        "night" => Box::new(Surface::night(gpu, g)?),
        "terrain" => Box::new(engine::geo::terrain::Terrain::new(gpu, g)?),
        "coast" => Box::new(Polylines::new(gpu, g, &lines::coastlines()?)),
        "borders" => Box::new(Polylines::new(gpu, g, &lines::borders()?)),
        "rivers" => Box::new(Polylines::new(gpu, g, &lines::rivers()?)),
        _ => return Err(format!("{id}: not a downloaded layer")),
    })
}

/// Adds `id` to `scene` once its data is in (the filler thread said so).
pub fn fill(scene: &mut SkyScene, gpu: &Gpu, id: &'static str, epoch: f64) -> Result<(), String> {
    let layer = fetched_layer(gpu, &scene.geo.geo, id, epoch)?;
    scene.geo.add(meta(id), layer);
    scene.missing.retain(|m| *m != id);
    Ok(())
}

/// What "missing" means to him: "the Earth's picture, the stars".
pub fn missing_words(missing: &[&str]) -> String {
    let v: Vec<&str> = missing
        .iter()
        .map(|id| match *id {
            "imagery" | "terrain" => "the Earth's picture",
            "stars" => "the stars",
            "relief" => "the shaded relief",
            "night" => "the city lights",
            "coast" | "borders" | "rivers" => "coasts, borders and rivers",
            _ => "a map layer",
        })
        .collect();
    let mut once: Vec<&str> = Vec::new();
    for w in v {
        if !once.contains(&w) {
            once.push(w);
        }
    }
    once.join(", ")
}

pub struct SkyFrame {
    pub stage: Stage,
    pub post: PostU,
    pub glyphs: Vec<Glyph>,
    pub geo: GeoFrame,
    /// The chased plane as a model, in the chase view.
    pub plane: Option<engine::geo::model::Pose>,
    /// Its kind of aircraft (the model's shape and size).
    pub plane_kind: Option<engine::geo::aircraft::Category>,
    /// The airport to build in 3D (the chased plane's, or the board's).
    pub airport: Option<skyfeeds::geo::LatLon>,
    /// The UI over it, in window pixels.
    pub paint: Paint,
    pub window: [u32; 2],
}

impl gfx::Frame for SkyFrame {
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
}

impl gfx::Scene for SkyScene {
    type Frame = SkyFrame;

    fn warmup(&self) -> f64 {
        1.0
    }

    fn advance(&mut self, _: &Gpu, _: &mut wgpu::CommandEncoder, _: &Views, _: &SkyFrame, dt: f32) {
        self.dt = dt;
    }

    fn seek(&mut self, _t: f64) {
        self.dt = 0.0;
    }

    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        views: &Views,
        frame: &SkyFrame,
        _: [u32; 2],
    ) {
        // DMSP's lights (a few km a texel) hand over to Black Marble's
        // (500 m) as its tiles come in close up, and the terminator's glow
        // is kept faint there. Aircraft shrink when the whole world shows.
        let zoom = frame.geo.view.target().zoom as f32;
        let k = 1.0 - ((zoom - 2.5) / 2.5).clamp(0.0, 1.0);
        let fine = self
            .geo
            .get_mut::<Streamed>("night_lights")
            .map_or(0.0, |l| l.shown());
        if let Some(n) = self.geo.get_mut::<Surface>("night") {
            n.u.p = [
                0.82 + 0.14 * (1.0 - k),
                1.0 - fine,
                0.04 + 0.11 * k,
                n.u.p[3],
            ];
        }
        if let Some(m) = self.geo.get_mut::<engine::geo::model::Model>("airliner") {
            m.pose = frame.plane;
            if let Some(c) = frame.plane_kind {
                m.set_category(gpu, c);
            }
        }
        if let Some(p) = frame.airport
            && let Some(a) = self
                .geo
                .get_mut::<engine::geo::airport::Airport>("airport3d")
        {
            a.load(p.lat, p.lon, 4000.0);
        }
        if let Some(a) = self.geo.get_mut::<Points>("aircraft") {
            a.size = (0.5 + zoom * 0.1).clamp(0.5, 1.0);
        }
        self.geo
            .prepare(gpu, enc, views, &frame.geo, std::mem::take(&mut self.dt));
        if crate::profile::on() {
            for (id, ms) in self.geo.prepare_ms() {
                if ms > 0.0 {
                    crate::profile::record_in("prepare: ", id, f64::from(ms));
                }
            }
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, _: &SkyFrame, _: [u32; 2]) {
        self.geo.draw(pass, views, 0);
    }
}

/// A layer's registry entry, with helper layers (an id the registry does
/// not list) drawn just after their parent.
fn meta(id: &'static str) -> Meta {
    layers::def(id).map_or_else(
        || {
            let (parent, n) = match id {
                "alert_pulses" => ("alerts", 1),
                "airliner" => ("aircraft", 1),
                "runways" => ("airports", -1),
                "night_lights" => ("night", 1),
                "sat_path" => ("satellites", -1),
                "launch_path" => ("launches", -1),
                "airport3d" => ("city", 1),
                "ash" => ("volcanoes", -1),
                "storm_points" => ("storms", 1),
                "storm_tracks" => ("storms", 2),
                "hms_fires" => ("smoke", 1),
                "tide" => ("buoys", 1),
                _ => ("", 0),
            };
            let order = layers::def(parent).map_or(99, |d| d.order) * 10 + n;
            Meta::new(id, id, order)
        },
        |d| {
            let m = layers::meta(d);
            Meta {
                order: m.order * 10,
                ..m
            }
        },
    )
}

/// Builds every layer on `gpu` (`epoch` is the app clock's zero, Unix
/// seconds) and the UI for an output of `format`.
pub fn build(gpu: &Gpu, format: wgpu::TextureFormat, epoch: f64) -> Result<SkyScene, String> {
    let mut geo = GeoScene::new(gpu);
    let g = &geo.geo;
    // What must be downloaded first: without it (offline on a first run)
    // the rest opens, and it is added when it arrives.
    let mut add: Vec<(&str, Box<dyn GeoLayer>)> = Vec::new();
    let mut missing = Vec::new();
    for id in FETCHED {
        match fetched_layer(gpu, g, id, epoch) {
            Ok(l) => add.push((id, l)),
            Err(e) => {
                eprintln!("skywatch: {id} not ready: {e}");
                missing.push(id);
            }
        }
    }
    add.push(("sentinel2", Box::new(Streamed::sentinel2(gpu, g))));
    add.push(("night_lights", Box::new(Streamed::lights(gpu, g))));
    // The flat cloud layer fades close up, where the 3D clouds take over.
    add.push((
        "clouds_ir",
        Box::new(Surface::clouds(gpu, g, 9000.0).far_only()),
    ));
    add.push((
        "clouds3d",
        Box::new(engine::geo::clouds::Clouds::new(gpu, g)?),
    ));
    add.push(("air", Box::new(engine::geo::sky::Air::new(gpu, g))));
    add.push((
        "airport3d",
        Box::new(engine::geo::airport::Airport::new(gpu, g)),
    ));
    add.push(("clouds_tc", Box::new(Surface::clouds(gpu, g, 8000.0).far_only())));
    add.push(("radar", Box::new(Surface::scalar(gpu, g, &Ramp::radar()))));
    add.push((
        "pressure",
        Box::new(Surface::scalar(gpu, g, &Ramp::pressure())),
    ));
    add.push((
        "isobars",
        Box::new(Surface::contours(
            gpu,
            g,
            4.0,
            1000.0,
            5.0,
            [1.0, 1.0, 1.0, 0.55],
        )),
    ));
    add.push(("graticule", Box::new(Surface::graticule(gpu, g, 10.0, 3.0))));
    add.push((
        "aurora",
        Box::new(Surface::scalar(
            gpu,
            g,
            &Ramp {
                stops: vec![
                    (0.0, [0.2, 1.0, 0.5, 0.0]),
                    (8.0, [0.2, 1.0, 0.5, 0.0]),
                    (25.0, [0.2, 1.0, 0.5, 0.35]),
                    (60.0, [0.4, 1.0, 0.6, 0.6]),
                    (100.0, [1.0, 0.4, 0.8, 0.75]),
                ],
            },
        )),
    ));
    for id in ["airways", "launch_path", "storm_tracks"] {
        add.push((id, Box::new(Polylines::new(gpu, g, &[]))));
    }
    for id in ["smoke", "nws_alerts", "wildfires", "storms", "cwas", "ash"] {
        add.push((id, Box::new(Areas::new(gpu, g))));
    }
    for id in ["airspace", "tfrs"] {
        add.push((id, Box::new(Volumes::new(gpu, g))));
    }
    for id in [
        "buoys",
        "navaids",
        "pireps",
        "volcanoes",
        "launches",
        "world",
        "storm_points",
        "hms_fires",
        "tide",
        "landmarks",
    ] {
        add.push((id, Box::new(Points::new(gpu, g))));
    }
    add.push(("hazards", Box::new(Polylines::new(gpu, g, &[]))));
    let mut jet = Wind::new(gpu, g);
    jet.alt_m = 10_400.0;
    jet.top_speed = 70.0;
    add.push(("wind_jet", Box::new(jet)));
    let mut sfc = Wind::new(gpu, g);
    sfc.alt_m = 10.0;
    sfc.top_speed = 20.0;
    sfc.speedup = 8000.0;
    add.push(("wind_sfc", Box::new(sfc)));
    add.push(("metars", Box::new(Points::new(gpu, g))));
    add.push(("lightning", Box::new(Points::new(gpu, g))));
    add.push(("quakes", Box::new(Pulses::new(gpu, g))));
    add.push(("fires", Box::new(Points::new(gpu, g))));
    add.push(("runways", Box::new(Polylines::new(gpu, g, &[]))));
    add.push(("airports", Box::new(Points::new(gpu, g))));
    add.push(("sat_path", Box::new(Polylines::new(gpu, g, &[]))));
    add.push(("satellites", Box::new(Points::new(gpu, g))));
    add.push(("trails", Box::new(Polylines::new(gpu, g, &[]))));
    add.push(("path", Box::new(Polylines::new(gpu, g, &[]))));
    let mut planes = Points::new(gpu, g);
    planes.tail_s = 25.0;
    planes.reckon_s = 1200.0;
    add.push(("aircraft", Box::new(planes)));
    let mut ring = Points::new(gpu, g);
    ring.tail_s = 0.0;
    add.push(("alerts", Box::new(ring)));
    add.push(("alert_pulses", Box::new(Pulses::new(gpu, g))));
    add.push((
        "airliner",
        Box::new(engine::geo::model::Model::aircraft(
            gpu,
            g,
            engine::geo::aircraft::Category::NarrowBody,
        )),
    ));
    // Downtown San Diego's buildings (OpenStreetMap, fetched once); without
    // them (offline on a first run) the rest still runs.
    match engine::geo::city::city(gpu, g, 32.7157, -117.1611, 1600.0) {
        Ok(c) => add.push(("city", Box::new(c))),
        Err(e) => eprintln!("skywatch: downtown in 3D: {e}"),
    }
    for (id, layer) in add {
        geo.add(meta(id), layer);
    }
    for id in [
        "metars",
        "lightning",
        "fires",
        "airports",
        "satellites",
        "buoys",
        "navaids",
        "pireps",
        "volcanoes",
        "launches",
        "storm_points",
    ] {
        if let Some(p) = geo.get_mut::<Points>(id) {
            p.tail_s = 0.0;
        }
    }
    Ok(SkyScene {
        geo,
        ui: Ui::new(&gpu.device, &gpu.queue, format),
        dt: 0.0,
        missing,
    })
}

/// Draws `frame` into `out`: the scene through the renderer, then the UI
/// at the window's size.
pub fn render(
    r: &mut gfx::Renderer,
    scene: &mut SkyScene,
    frame: &mut SkyFrame,
    size: [u32; 2],
    out: &wgpu::TextureView,
    prof: &mut crate::profile::Profile,
) {
    prof.stage("render", || r.render(scene, frame, size, out));
    let (device, queue) = (r.gpu.device.clone(), r.gpu.queue.clone());
    prof.stage("ui", || {
        scene
            .ui
            .draw(&device, &queue, &frame.paint, out, frame.window)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each missing thing named once, in words, whichever layers share it.
    #[test]
    fn missing_is_said_once() {
        assert_eq!(
            missing_words(&["imagery", "stars", "terrain", "coast", "rivers"]),
            "the Earth's picture, the stars, coasts, borders and rivers"
        );
        assert_eq!(missing_words(&[]), "");
    }
}
