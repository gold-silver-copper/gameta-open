//! The camera's ground glass and the wash drawing developed from it.
//! A survey is drawn from terrain sections, a field print from a full
//! optical scene. Both use the same glass, wash and paper.
use super::{Fix, Pair, Point, Study, Visibility, heading, project};
mod book;
mod camera;
mod film;
use crate::chunks::scale_at;
use crate::cockpit::Shop;
use crate::render::Finish;
use crate::terrain::Land;
use crate::traverse::START;
use crate::walker::Walker;
pub use book::Book;
pub use camera::{Cell, Lens, Photo, Print};
pub use film::SIZE;
use glam::{DVec2, Vec3, vec3};
use std::fmt::Write as _;
use gpu::{Color, Paint, Rect, rgb};

const CASE: Color = rgb(0x15242c);
const INK: Color = rgb(0x102236);
const BRASS: Color = rgb(0xd2a767);
const PAPER: Color = rgb(0xede5cb);
const ORANGE: Color = rgb(0xf28745);
const LOCK: Color = rgb(0x83e1be);

pub(super) fn frame(screen: Rect) -> Rect {
    let width = (screen.w * 0.88).min(screen.h * 1.47);
    Rect::new(
        (screen.w - width) * 0.5,
        (screen.h - width * 0.5) * 0.5,
        width,
        width * 0.5,
    )
}

pub(super) fn fov(screen: Rect, study: Study) -> f32 {
    2. * (screen.h * study.brief().lens as f32 / frame(screen).w).atan()
}

fn on_plate(r: Rect, p: DVec2) -> (f32, f32) {
    (
        r.x + r.w * (0.5 + 0.5 * p.x as f32),
        r.y + r.h * (0.5 - p.y as f32),
    )
}

fn label(p: &mut Paint, x: f32, y: f32, text: &str, color: Color) {
    let old = p.dot;
    p.dot = old.min(
        (frame(p.clip()).w * old / p.text_width(text).max(old))
            .floor()
            .max(1.),
    );
    p.text(
        x - 0.5 * p.text_width(text),
        y - 0.5 * p.line_height(),
        text,
        color,
    );
    p.dot = old;
}

fn water_ink(visible: Visibility) -> Color {
    match visible {
        Visibility::Clear => LOCK,
        Visibility::Inland => ORANGE,
        Visibility::Fog | Visibility::Ridge => PAPER,
    }
}

fn bezel(p: &mut Paint, w: Walker, ink: Color) {
    let screen = p.clip();
    let r = frame(screen);
    let d = p.dot;
    let (cx, cy) = (screen.w / 2., screen.h / 2.);
    // Hood, brass bezel, plate catches and knurled winders. Keep the
    // middle entirely clear: the landscape is the live image.
    for strip in [
        Rect::new(0., 0., screen.w, r.y),
        Rect::new(0., r.bottom(), screen.w, r.y),
        Rect::new(0., r.y, r.x, r.h),
        Rect::new(r.right(), r.y, r.x, r.h),
    ] {
        let enamel = rgb(0x293f45);
        p.rect_grad(strip, [enamel, CASE, INK, CASE]);
    }
    p.outline(r.shrink(-7. * d), d, rgb(0x5a6460));
    p.outline(r.shrink(-4. * d), 4. * d, INK);
    p.outline(r.shrink(-3. * d), d, ink);
    for side in [-1., 1.] {
        let x = cx + side * (r.w * 0.5 + r.x * 0.5);
        for y in [r.y, r.bottom()] {
            p.disc((x, y), 4. * d, INK);
            p.disc((x, y), 3. * d, BRASS);
            p.line((x - 2. * d, y + d), (x + 2. * d, y - d), d, CASE);
        }
        // The two adjusting drums track the actual head angles. The
        // centre marks are fixed to the casing, the fluting moves.
        let drum = Rect::new(x - 8. * d, cy - 27. * d, 16. * d, 54. * d);
        p.round_rect(drum.shrink(-2. * d), 3. * d, INK);
        let light = rgb(0xe3be80);
        let shadow = rgb(0x775538);
        p.rect_grad(drum, [shadow, shadow, BRASS, BRASS]);
        let angle = if side < 0. { w.yaw() } else { w.pitch };
        let phase = (angle.to_degrees() * 0.2).rem_euclid(1.);
        for i in -9..9 {
            let dy = (i as f32 + phase) * 3.;
            let shade = 1. - (dy / 27.).abs();
            p.rect(
                Rect::new(x - 8. * d, cy + dy * d, 16. * d, d),
                INK.with_alpha(0.65),
            );
            p.rect(
                Rect::new(x - 8. * d, cy + (dy + 1.) * d, 16. * d, d),
                shadow.mix(light, shade),
            );
        }
        p.rect(Rect::new(x - 8. * d, cy - d, 16. * d, 2. * d), INK);
        p.rect(Rect::new(x - 6. * d, cy - d, 12. * d, d), ink);
    }
}

pub(super) fn finder(
    p: &mut Paint,
    w: Walker,
    fix: Fix,
    visible: Visibility,
    warmth: f32,
    sight: f32,
    time: f64,
) {
    let screen = p.clip();
    let r = frame(screen);
    let d = p.dot;
    let cx = screen.w * 0.5;
    let condition = fix.aim(visible);
    let ink = if condition.is_ok() { LOCK } else { BRASS };
    bezel(p, w, ink);
    p.push_clip(r);
    // A vertical wire is a plane of constant azimuth. It leans in
    // perspective as the lens tilts up. Tick marks are in map degrees.
    let pitch = f64::from(w.pitch);
    let lens = fix.study.brief().lens;
    let wire = |angle: f64, y: f64| {
        on_plate(
            r,
            DVec2::new(
                angle.to_radians().tan() * (pitch.cos() / lens - y * pitch.sin()),
                y,
            ),
        )
    };
    for i in -45..=45 {
        let x = wire(f64::from(i), -0.5).0;
        let length = if i % 5 == 0 { 6. } else { 3. };
        p.rect(Rect::new(x, r.bottom() - d * length, d, length * d), INK);
    }
    let level = fix.study.brief().headroom.to_radians().tan() / lens;
    // Witness for the middle of the two elevations, not a third sight.
    let (_, middle) = wire(0., level);
    p.line((cx - 7. * d, middle), (cx + 7. * d, middle), d, INK);
    p.line((cx, middle - 4. * d), (cx, middle + 4. * d), d, INK);
    let opening = fix.study.brief().opening;
    for sign in [-1., 1.] {
        if opening == 0. && sign < 0. {
            continue;
        }
        let angle = sign * opening * 0.5;
        let top = wire(angle, 0.33);
        let bottom = wire(angle, -0.22);
        let (x, y) = wire(angle, level);
        p.line(top, bottom, d, INK.with_alpha(0.72));
        p.line((x - 12. * d, y), (x + 12. * d, y), d, INK);
        for h in [level - 0.16, level + 0.16] {
            let (u, v) = wire(angle, h);
            p.line((u - 5. * d, v), (u + 5. * d, v), d, BRASS);
        }
    }
    if let Some(v) = fix.waterline
        && v.y.abs() < 0.5
        && v.x.abs() < 0.85
    {
        let (x, y) = on_plate(r, v);
        let colour = water_ink(visible);
        p.line((x - 16. * d, y), (x + 16. * d, y), 2. * d, INK);
        p.line((x - 13. * d, y), (x + 13. * d, y), d, colour);
    }
    for mark in fix.rings(visible) {
        let (x, y) = on_plate(r, mark);
        if !r.contains((x, y)) {
            continue;
        }
        let tone = if condition.is_ok() { LOCK } else { ORANGE };
        p.arc((x, y), 5. * d, 8. * d, 0., std::f32::consts::TAU, INK);
        p.arc((x, y), 6. * d, 7. * d, 0., std::f32::consts::TAU, tone);
    }
    p.pop_clip();
    let (_, _, _, hour, minute) = crate::sky::calendar(time);
    let mut buf = String::with_capacity(64);
    buf.push_str(fix.study.brief().title);
    buf.make_ascii_uppercase();
    buf.push_str("    ");
    match fix.study {
        Study::Spires => {
            let _ = write!(buf, "{:.1} / {opening} deg     SIGHT {sight:.0} m", fix.span);
        }
        Study::Organ => {
            let _ = write!(buf, "OFFSET {:+.1} deg    RISE {:.1} deg", fix.span, fix.rise);
        }
        Study::Transit => {
            let _ = write!(
                buf,
                "{hour:02}:{minute:02} UTC   ACROSS {:+.1}   ABOVE {:+.1} deg",
                fix.span, fix.rise
            );
        }
    }
    label(p, cx, r.y * 0.46, &buf, ink);
    let prompt = condition
        .as_ref()
        .err()
        .map_or("On the wires   E expose plate", String::as_str);
    label(
        p,
        cx,
        r.bottom() + r.y * 0.42,
        prompt,
        if condition.is_ok() { LOCK } else { PAPER },
    );
    let help = match fix.study {
        Study::Spires => {
            buf.clear();
            let _ = write!(buf, "Mouse aim   Q lower   M map   Warmth {warmth:.0}%");
            buf.as_str()
        }
        Study::Organ => "Mouse aim   Q move tripod   M map",
        Study::Transit => "J/K -/+ 5 min   Mouse aim   Q move   M map",
    };
    label(p, cx, r.bottom() + r.y * 0.77, help, BRASS);
}

const WIDTH: usize = 240;
const HEIGHT: usize = WIDTH / 2;

#[derive(Debug, PartialEq)]
pub struct Plate {
    pub(super) fix: Fix,
    eye: Point,
    yaw: f32,
    pitch: f32,
    time: f64,
    wash: Wash,
}

#[derive(Debug, PartialEq)]
struct Wash {
    // Each column is a stack of strokes, from the foot of the print
    // towards the skyline. Occluded points add no ink.
    columns: Vec<Vec<(usize, Color)>>,
}

fn mat(p: &mut Paint) -> Rect {
    let screen = p.clip();
    let r = frame(screen);
    let d = p.dot;
    p.rect(screen, INK.with_alpha(0.78));
    let mat = Rect::new(r.x - d * 10., d * 4., r.w + d * 20., screen.h - 8. * d);
    p.rect(mat, PAPER);
    p.outline(mat.shrink(3. * d), d, rgb(0xaca58e));
    r
}

impl Plate {
    pub(super) fn expose(land: &mut impl Land, w: Walker, fix: Fix, time: f64) -> Self {
        let study = fix.study;
        let lens = study.brief().lens;
        let eye = Point::eye(w);
        let yaw = w.yaw();
        let forward = heading(f64::from(yaw));
        let right = -forward.perp();
        let k = scale_at(w.x(), w.y());
        let mut wash = Wash::blank();
        // Sweep sections of the actual relief away from this operator.
        // The distance of a section is measured along the horizontal
        // sight axis. Project *after* sampling height, including tilt.
        // Two metres near the waterline; on the far shore the sea
        // vista needs a longer sweep, not an artificial cut at 3 km.
        let coast = study == Study::Transit;
        let [_, solar] = fix.marks;
        let (s, c) = f64::from(w.pitch).sin_cos();
        let sections = if coast {
            230 + (super::season::FAR_SHORE - 3880) / 80
        } else {
            210
        };
        for step in 1..=sections {
            let depth = match step {
                _ if !coast => f64::from(step) * 16.,
                1..=40 => f64::from(step) * 2.,
                41..=230 => 80. + f64::from(step - 40) * 20.,
                _ => 3880. + f64::from(step - 230) * 80.,
            };
            let mut last: Option<(DVec2, f64)> = None;
            // One step per image column or per quarter survey cell,
            // whichever is coarser. Near the lens the old fixed angular
            // step sampled the same patch hundreds of times per metre.
            let near = coast && depth <= 80.;
            let dx = (depth * lens / 120.).max(if near { 2. } else { 8. });
            let half = (depth * lens * 1.45 / dx).ceil() as i32;
            for sample in -half..=half {
                let side = f64::from(sample) * dx;
                let at = eye.at + (depth * forward + side * right) / k;
                let ground =
                    land.ground(at.x, at.y, if near { crate::walker::FOOTING } else { 16. });
                let height = eye.above(f64::from(ground.h), depth.hypot(side));
                let Some(uv) = project(side, depth, height, f64::from(w.pitch)) else {
                    last = None;
                    continue;
                };
                let uv = uv / lens;
                let Some((before, prev)) = last.replace((uv, height)) else {
                    continue;
                };
                let x0 = (before.x + 1.) * WIDTH as f64 * 0.5;
                let x1 = (uv.x + 1.) * WIDTH as f64 * 0.5;
                if x1 <= x0 {
                    continue;
                }
                let shade = ((height - prev) / dx).clamp(-1., 1.) as f32;
                let pigment = match (ground.rock > 0.38, (shade * 2.8).round() as i32) {
                    _ if ground.sea => rgb(0x183756),
                    (true, n) if study == Study::Transit => {
                        if n < 1 {
                            rgb(0x392d54)
                        } else {
                            rgb(0x85576b)
                        }
                    }
                    (false, n) if study == Study::Transit => {
                        if n < 0 {
                            rgb(0x94758b)
                        } else {
                            rgb(0xf1c9b2)
                        }
                    }
                    (false, n) if study == Study::Organ => match n {
                        ..=-1 => rgb(0x357299),
                        0 => rgb(0x71b5cd),
                        1 => rgb(0xc6e6df),
                        _ => rgb(0xfff4ce),
                    },
                    (true, ..=-1) => rgb(0x142d47),
                    (true, 0) => rgb(0x274763),
                    (true, 1) => rgb(0x3c6179),
                    (true, _) => rgb(0x69828b),
                    (false, ..=-1) => rgb(0x789dac),
                    (false, 0) => rgb(0xb4ced1),
                    (false, 1) => rgb(0xcee0d9),
                    (false, _) => rgb(0xffefcd),
                }
                .mix(
                    PAPER,
                    match study {
                        Study::Organ => (depth as f32 / 400.).floor().min(6.) * 0.076,
                        Study::Transit => (depth as f32 / 1200.).floor().min(6.) * 0.058,
                        Study::Spires => (step / 20) as f32 * 0.028,
                    },
                );
                let start = (x0 - 0.5).ceil() as usize;
                let end = ((x1 - 0.5).ceil() as usize).min(WIDTH);
                for col in start..end {
                    let t = (col as f64 + 0.5 - x0) / (x1 - x0);
                    let top = ((0.5 - (before.y + t * (uv.y - before.y))) * HEIGHT as f64).round()
                        as usize;
                    let Some(stack) = wash.columns.get_mut(col) else {
                        continue;
                    };
                    if top >= stack.last().map_or(HEIGHT, |&(y, _)| y) {
                        continue;
                    }
                    // Keep the broken path of light on the water. A
                    // single azimuth leans on the film as the lens tips.
                    let mut pigment = pigment;
                    if coast
                        && ground.sea
                        && let Some(sun) = solar
                    {
                        let v = 0.5 - top as f64 / HEIGHT as f64;
                        let axis = sun.x * (c - lens * v * s) / (c - lens * sun.y * s);
                        let u = (col as f64 + 0.5) / 120. - 1.;
                        let fringe = (u - axis).abs();
                        let width = 0.014 + 0.003 * ((top * 7) % 19) as f64;
                        if fringe < width && !top.is_multiple_of(5) {
                            pigment = if fringe < width * 0.44 {
                                rgb(0xffcf79)
                            } else {
                                rgb(0xe78b52)
                            };
                        }
                    }
                    Wash::lay(stack, top, pigment);
                }
            }
        }
        Self {
            fix,
            eye,
            yaw,
            pitch: w.pitch,
            time,
            wash,
        }
    }

    pub(super) fn draw(&self, p: &mut Paint, book: bool) {
        let screen = p.clip();
        let r = mat(p);
        let d = p.dot;
        let cx = screen.w * 0.5;
        let (lat, lon) = antarctica::tiles::proj::to_geo(self.eye.at.x, self.eye.at.y);
        let (yy, mo, day, hh, mm) = crate::sky::calendar(self.time);
        let brief = self.fix.study.brief();
        let mut buf = String::with_capacity(96);
        let _ = write!(buf, "{}  /  {}", brief.region, brief.title);
        buf.make_ascii_uppercase();
        let _ = write!(buf, "    {yy}-{mo:02}-{day:02}  {hh:02}:{mm:02} UTC");
        label(p, cx, r.y * 0.52, &buf, INK);
        self.landscape(p, r);
        p.outline(r, d, INK);
        for (i, mark) in self.fix.marks.iter().flatten().enumerate() {
            let (x, y) = on_plate(r, *mark);
            if self.fix.study == Study::Spires {
                p.line((x, y - 24. * d), (x, y - 3. * d), d, ORANGE);
                label(p, x, y - 30. * d, if i == 0 { "I" } else { "II" }, PAPER);
            } else {
                let side = if i == 0 { -1. } else { 1. };
                p.line((x + side * 6. * d, y), (x + side * 24. * d, y), d, ORANGE);
            }
        }
        buf.clear();
        let _ = write!(
            buf,
            "{:.4}S  {:.4}{}   {:.0}m   ",
            -lat,
            lon.abs(),
            if lon < 0. { "W" } else { "E" },
            self.eye.height,
        );
        match self.fix.study {
            Study::Spires => { let _ = write!(buf, "{:.1} deg", self.fix.span); }
            Study::Organ => { let _ = write!(buf, "Rise {:.1} deg", self.fix.rise); }
            Study::Transit => { let _ = write!(buf, "Sun +{:.1} deg", self.fix.rise); }
        }
        let _ = write!(
            buf,
            "   Grid {:.1}   Tilt {:+.1}",
            self.yaw.to_degrees(),
            self.pitch.to_degrees()
        );
        label(p, cx, r.bottom() + r.y * 0.30, &buf, INK);
        label(
            p,
            cx,
            r.bottom() + r.y * 0.64,
            if book {
                "Fieldbook   E or click to close"
            } else if self.fix.study == Study::Spires {
                "Filed above the bunks   E close"
            } else {
                "Filed in fieldbook   E retake   M B view all"
            },
            rgb(0x994a32),
        );
    }

    fn landscape(&self, p: &mut Paint, r: Rect) {
        let (lat, lon) = antarctica::tiles::proj::to_geo(self.eye.at.x, self.eye.at.y);
        let sun = crate::sky::sun(self.time, lat, lon).elevation;
        let high = (sun as f32 / 32.).clamp(0., 1.);
        let blue = rgb(0x162743).mix(rgb(0x346081), high);
        let amber = rgb(0xffb27e).mix(rgb(0xd9e9d9), high);
        let sky = if self.fix.study == Study::Transit {
            [rgb(0x54295d), rgb(0x67395a), rgb(0xffcf75), rgb(0xf28262)]
        } else {
            [blue, blue, amber, amber]
        };
        p.rect_grad(r, sky);
        if self.fix.study == Study::Transit
            && let [_, Some(sun)] = self.fix.marks
        {
            let at = on_plate(r, sun);
            for scale in [0.21, 0.17, 0.135, 0.105, 0.08, 0.06, 0.04] {
                p.disc(at, r.h * scale, rgb(0xffc470).with_alpha(0.074));
            }
            p.disc(at, r.h * 0.024, rgb(0xfff4ba));
        }
        self.wash.draw(p, r);
    }
}

impl Wash {
    fn blank() -> Self {
        Self {
            columns: vec![Vec::new(); WIDTH],
        }
    }

    fn lay(stack: &mut Vec<(usize, Color)>, top: usize, pigment: Color) {
        if let Some((y, ink)) = stack.last_mut()
            && *ink == pigment
        {
            *y = top;
        } else {
            stack.push((top, pigment));
        }
    }

    fn draw(&self, p: &mut Paint, r: Rect) {
        self.strokes(|left, right, top, bottom, ink| {
            // Snap shared edges, never origin and width independently:
            // a half-pixel roundoff opened a slit through the ice.
            let x = |t: f32| (r.x + t * r.w).round();
            let y = |t: f32| (r.y + t * r.h).round();
            p.rect(
                Rect::new(x(left), y(top), x(right) - x(left), y(bottom) - y(top)),
                ink,
            );
        });
    }

    // Both physical print and folio consume the same wash, in paper units.
    fn strokes(&self, mut stroke: impl FnMut(f32, f32, f32, f32, Color)) {
        for (i, column) in self.columns.iter().enumerate() {
            let mut bottom = 1.;
            for &(y, ink) in column {
                let top = y as f32 / HEIGHT as f32;
                stroke(
                    i as f32 / WIDTH as f32,
                    (i + 1) as f32 / WIDTH as f32,
                    top,
                    bottom,
                    ink,
                );
                bottom = top;
            }
        }
    }
}

impl super::Trip {
    pub fn pin(&self, m: &mut Shop<'_>) {
        m.part(Vec3::ZERO, vec3(2.45, 1.47, 0.075), [0.49, 0.225, 0.096]);
        m.part(
            vec3(0., 0., 0.045),
            vec3(2.31, 1.33, 0.015),
            [0.86, 0.74, 0.50],
        );
        let ink = [0.035, 0.12, 0.13];
        m.legend(vec3(0., 0.55, 0.06), "TWIN SPIRES", 0.083, ink);
        for x in [-1.07, 1.07] {
            m.disc(vec3(x, 0.57, 0.066), 0.024, [0.76, 0.062, 0.017]);
        }
        if let Some(plate) = self.plate() {
            plate.wash.strokes(|left, right, top, bottom, ink| {
                let at = |u, v| vec3(u * 2. - 1., 0.45 - v, 0.06);
                let [r, g, b, _] = ink.linear();
                m.face(
                    [
                        at(left, bottom),
                        at(right, bottom),
                        at(right, top),
                        at(left, top),
                    ],
                    [r, g, b],
                    Finish::Matte,
                );
            });
            return;
        }
        let base = vec3(0.43, -0.36, 0.065);
        let Pair::Rocks(peaks) = self.pair else {
            return;
        };
        for (point, tag) in peaks.iter().zip(["I", "II"]) {
            let d = (point.at - START) / 1750.;
            let at = base + vec3(d.x as f32, d.y as f32, 0.);
            m.rod(base, at, 0.009, ink);
            m.disc(at + Vec3::Z * 0.01, 0.04, [0.76, 0.062, 0.017]);
            m.legend(at - Vec3::X * 0.13, tag, 0.083, ink);
        }
        m.legend(base - Vec3::Y * 0.11, "KESTREL", 0.075, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{Sampler, Store};
    use glam::Mat4;

    #[test]
    fn an_obscured_wire_does_not_confirm_water() {
        for obscured in [Visibility::Fog, Visibility::Ridge] {
            assert_ne!(water_ink(obscured), water_ink(Visibility::Clear));
            assert_ne!(water_ink(obscured), water_ink(Visibility::Inland));
        }
    }

    #[test]
    fn ground_glass_and_world_projection_agree_at_any_screen_shape() {
        for (width, height) in [(960., 540.), (1100., 800.), (2520., 1080.)] {
            let r = frame(Rect::new(0., 0., width, height));
            for study in Study::ALL {
                let fov = fov(Rect::new(0., 0., width, height), study);
                for pitch in [-0.4_f32, 0., 0.6] {
                    let vp = gpu::depth::projection(fov, width / height, 0.05)
                        * Mat4::from_rotation_x(-pitch);
                    for point in [vec3(-52., 34., -100.), vec3(40., 5., -80.)] {
                        let v = vp.project_point3(point);
                        let plate = project(
                            f64::from(point.x),
                            -f64::from(point.z),
                            f64::from(point.y),
                            f64::from(pitch),
                        )
                        .unwrap();
                        let (x, y) = on_plate(r, plate / study.brief().lens);
                        assert!(
                            (x - width * (1. + v.x) * 0.5).abs() < 0.01
                                && (y - height * (1. - v.y) * 0.5).abs() < 0.01
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn adjacent_ink_strokes_tile_the_print_even_at_fractional_scales() {
        let sheet = Wash {
            columns: vec![vec![(0, INK)]; WIDTH],
        };
        for width in [960., 1280., 1919.] {
            let screen = Rect::new(0., 0., width, width * 9. / 16.);
            let mut p = Paint::new(screen, 1.);
            let r = frame(screen);
            sheet.draw(&mut p, r);
            let mut edge = r.x.round();
            for mark in &p.marks {
                let gpu::Shape::Rect([left, _, right, _]) = mark.shape else {
                    panic!("not a stroke")
                };
                assert_eq!(left, edge, "gap or overlap at {width}");
                edge = right;
            }
            assert_eq!(edge, r.right().round());
        }
    }

    #[test]
    fn tilting_up_lowers_the_measured_skyline_and_panning_right_moves_it_left() -> Result<(), String>
    {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let land = &mut Sampler::new(&store);
        let peaks = Study::Spires
            .brief()
            .subjects
            .map(|at| Point::ground(land, at));
        let p = START + DVec2::new(-150., 150.);
        let mut w = Walker::set_down(land, p.x, p.y, 0.).ok_or("no station")?;
        let f = Fix::read(Study::Spires, Point::eye(w), peaks, 0., 0., 0.);
        let mut expose = |pan: f64, tilt: f64| {
            w.set_yaw((f.turn + pan).to_radians() as f32);
            w.pitch = (f.tilt + tilt).to_radians() as f32;
            let frame = Fix::read(
                Study::Spires,
                Point::eye(w),
                peaks,
                f64::from(w.yaw()),
                f64::from(w.pitch),
                0.,
            );
            assert!(frame.aim(Visibility::Clear).is_ok());
            Plate::expose(land, w, frame, 0.)
        };
        let silhouette = |plate: &Plate| {
            plate
                .wash
                .columns
                .iter()
                .map(|c| c.last().map_or(HEIGHT, |&(top, _)| top))
                .collect::<Vec<_>>()
        };
        let low = expose(0., -2.);
        let high = expose(0., 2.);
        let pan = expose(1.8, -2.);
        let a = silhouette(&low);
        let b = silhouette(&high);
        let c = silhouette(&pan);
        assert!(a.iter().zip(&b).filter(|(x, y)| x < y).count() > WIDTH * 3 / 4);
        // A pan mostly translates the terrain on the plate. Shifting the
        // old profile left should explain the new one better than no shift.
        let mismatch = |shift| {
            a.iter()
                .skip(shift)
                .zip(&c)
                .map(|(x, y)| x.abs_diff(*y))
                .sum::<usize>()
        };
        assert!(mismatch(4) < mismatch(0));
        for plate in [low, high, pan] {
            for mark in plate.fix.marks.into_iter().flatten() {
                let i = ((mark.x + 1.) * WIDTH as f64 * 0.5) as usize;
                let y = plate.wash.columns[i].last().ok_or("unpainted peak")?.0;
                assert!((y as f64 / HEIGHT as f64 - (0.5 - mark.y)).abs() < 0.04);
            }
        }
        Ok(())
    }
}
