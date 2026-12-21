//! The small field camera. The proof belongs to the screen, never to a
//! numbered mount until the player accepts it. No survey is started here.
use super::{BRASS, Book, CASE, INK, PAPER, Study, Wash, bezel, film, frame, label, mat};
use crate::app::{Act, Screen};
use crate::render::View;
use crate::walker::Walker;
use gpu::{Paint, Rect, rgb};
use std::sync::Arc;
use window::{Input, KeyCode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lens {
    Wide,
    Normal,
    Long,
}

impl Lens {
    fn degrees(self) -> f32 {
        match self {
            Self::Wide => 90.,
            Self::Normal => 60.,
            Self::Long => 28.,
        }
    }

    pub fn finder(self, screen: Rect) -> f32 {
        self.fov(frame(screen).w / screen.h)
    }

    pub fn fov(self, aspect: f32) -> f32 {
        2. * ((0.5 * self.degrees()).to_radians().tan() / aspect).atan()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Study(Study),
    Field(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Photo {
    Finder(Lens),
    Shutter(Lens),
    Proof(Arc<Print>),
    Sheet(Option<Arc<Print>>),
    Read(Cell),
    Failed,
}

#[derive(Debug, PartialEq)]
pub struct Print {
    wash: Wash,
    lens: Lens,
    place: String,
    pose: String,
    pub(super) date: String,
}

impl Print {
    pub fn develop(
        picture: &gpu::Picture,
        gpu: &gpu::Gpu,
        view: &View,
        lens: Lens,
        place: String,
        time: f64,
    ) -> Result<Self, String> {
        let pixels = picture.pixels(gpu).map_err(|e| e.0)?;
        let wash = film::develop(&pixels, picture.format(), view)
            .ok_or_else(|| format!("Unsupported film format {:?}", picture.format()))?;
        let (year, month, day, hour, minute) = crate::sky::calendar(time);
        let (lat, lon) = antarctica::tiles::proj::to_geo(view.x, view.y);
        let forward = -view.axes.z_axis;
        let yaw = forward.x.atan2(-forward.z).to_degrees().rem_euclid(360.) + 0.;
        let tilt = forward.y.asin().to_degrees() + 0.;
        Ok(Self {
            wash,
            lens,
            place,
            date: format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02} UTC"),
            pose: format!(
                "{:.4}S {:.4}{}  Grid {yaw:.1}  Tilt {tilt:+.1}  Lens {:.0}  Sun {:+.1}",
                -lat,
                lon.abs(),
                if lon < 0. { "W" } else { "E" },
                lens.degrees(),
                view.sun_disc_elevation
            ),
        })
    }

    pub(super) fn image(&self, p: &mut Paint, r: Rect) {
        self.wash.draw(p, r);
    }

    pub(super) fn draw(&self, p: &mut Paint, action: &str) {
        let r = mat(p);
        let x = p.clip().w / 2.;
        label(
            p,
            x,
            r.y * 0.52,
            &format!("{}    /    {}", self.place, self.date),
            INK,
        );
        self.image(p, r);
        p.outline(r, p.dot, INK);
        label(p, x, r.bottom() + r.y * 0.30, &self.pose, INK);
        label(p, x, r.bottom() + r.y * 0.64, action, rgb(0x994a32));
    }
}

impl Photo {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Finder(_) => "camera",
            Self::Shutter(_) => "shutter",
            Self::Proof(_) => "proof",
            Self::Sheet(None) => "contacts",
            Self::Sheet(Some(_)) => "replace",
            Self::Read(_) => "enlarged",
            Self::Failed => "failed",
        }
    }

    pub fn key(&self, book: &mut Book, input: &Input, back: bool, field: bool) -> Option<Screen> {
        use KeyCode::*;
        let key = |k| input.key_pressed(k);
        let slot = [Digit1, Digit2, Digit3].into_iter().position(key);
        let next = match self {
            Self::Finder(_) if back || key(KeyQ) || key(KeyF) => return Some(Screen::Walk),
            Self::Finder(lens) => {
                let lens = match slot {
                    Some(0) => Lens::Wide,
                    Some(1) => Lens::Normal,
                    Some(2) => Lens::Long,
                    _ => *lens,
                };
                if key(KeyE) {
                    Self::Shutter(lens)
                } else {
                    Self::Finder(lens)
                }
            }
            Self::Proof(print) if key(KeyE) => book.keep(Arc::clone(print)),
            Self::Proof(print) if key(KeyQ) => Self::Finder(print.lens),
            Self::Proof(_) | Self::Failed if back || key(KeyF) => return Some(Screen::Walk),
            Self::Sheet(Some(print)) if back || key(KeyQ) => Self::Proof(Arc::clone(print)),
            Self::Sheet(None) if back => return Some(Screen::Map),
            Self::Sheet(None) if key(KeyB) => return Some(Screen::Book(None)),
            Self::Sheet(None) if field && key(KeyF) => return Some(Screen::Walk),
            Self::Sheet(pending) => {
                let cell = slot.map(Cell::Field).or_else(|| {
                    Study::ALL
                        .into_iter()
                        .zip([KeyQ, KeyW, KeyE])
                        .find(|(_, k)| key(*k))
                        .map(|(s, _)| Cell::Study(s))
                })?;
                book.pick(cell, pending.as_ref())?
            }
            Self::Read(_) if key(KeyE) || back => Self::Sheet(None),
            _ => return None,
        };
        Some(Screen::Photo(next))
    }

    pub fn draw(
        &self,
        p: &mut Paint,
        book: &Book,
        ui: &mut ui::Ui<Act>,
        walker: Option<Walker>,
        time: f64,
    ) {
        let screen = p.clip();
        let cx = screen.w / 2.;
        match self {
            Self::Finder(lens) => {
                if let Some(w) = walker {
                    bezel(p, w, BRASS);
                    let r = frame(screen);
                    let (_, _, _, hh, mm) = crate::sky::calendar(time);
                    label(
                        p,
                        cx,
                        r.y * 0.45,
                        &format!(
                            "FIELD CAMERA   /   {:.0} deg    {hh:02}:{mm:02} UTC",
                            lens.degrees()
                        ),
                        PAPER,
                    );
                    label(
                        p,
                        cx,
                        r.bottom() + r.y * 0.36,
                        "Mouse aim   1 wide   2 normal   3 long",
                        BRASS,
                    );
                    label(
                        p,
                        cx,
                        r.bottom() + r.y * 0.74,
                        "J/K -/+ 5 min   E expose   F lower",
                        PAPER,
                    );
                }
            }
            Self::Shutter(_) => p.rect(screen, CASE),
            Self::Proof(print) => print.draw(
                p,
                if book.full() {
                    "E choose a print to replace   Q retake   F discard"
                } else {
                    "E keep   Q retake   F discard"
                },
            ),
            Self::Sheet(pending) => book.sheet(p, ui, pending.as_deref(), walker.is_some()),
            Self::Read(cell) => {
                book.enlarge(p, *cell);
                ui.area(screen, Act::Contacts);
            }
            Self::Failed => {
                p.rect(screen, INK);
                label(
                    p,
                    cx,
                    screen.h / 2.,
                    "Cannot develop this exposure   F return",
                    PAPER,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use window::Button;

    #[test]
    fn a_negative_covers_exactly_the_ground_glass_for_each_lens() {
        for (w, h) in [(960., 540.), (960., 1500.), (3200., 900.)] {
            let screen = Rect::new(0., 0., w, h);
            let crop = frame(screen);
            for lens in [Lens::Wide, Lens::Normal, Lens::Long] {
                let glass = gpu::depth::projection(lens.finder(screen), w / h, 0.05);
                let film = gpu::depth::projection(lens.fov(2.), 2., 0.05);
                for point in [glam::vec3(0.1, 0.08, -1.), glam::vec3(-0.19, -0.09, -1.)] {
                    let a = glass.project_point3(point);
                    let b = film.project_point3(point);
                    assert!(
                        (w * a.x - crop.w * b.x).abs() < 0.001
                            && (h * a.y - crop.h * b.y).abs() < 0.001
                    );
                }
            }
        }
    }

    #[test]
    fn cancelling_or_replacing_preserves_the_other_mounts() {
        // Track which exposures the book keeps, not their pixel values.
        let proof = || {
            Arc::new(Print {
                wash: Wash::blank(),
                lens: Lens::Long,
                place: String::new(),
                pose: String::new(),
                date: String::new(),
            })
        };
        let mut book = Book::default();
        let old = std::array::from_fn::<_, 3, _>(|_| {
            let print = proof();
            let id = Arc::downgrade(&print);
            assert!(matches!(book.keep(print), Photo::Sheet(None)));
            id
        });
        let mut press = |state: &Photo, key| {
            let mut input = Input::default();
            input.press(Button::Key(key));
            state.key(&mut book, &input, false, true)
        };
        let state = Photo::Proof(proof());
        let Some(Screen::Photo(choose)) = press(&state, KeyCode::KeyE) else {
            panic!("no chooser")
        };
        assert!(matches!(choose, Photo::Sheet(Some(_))));
        assert!(
            press(&choose, KeyCode::KeyW).is_none(),
            "cannot replace a survey"
        );
        assert!(matches!(
            press(&choose, KeyCode::KeyQ),
            Some(Screen::Photo(Photo::Proof(_)))
        ));
        assert!(matches!(
            press(&state, KeyCode::KeyQ),
            Some(Screen::Photo(Photo::Finder(Lens::Long)))
        ));
        assert!(old.iter().all(|id| id.upgrade().is_some()));
        assert!(matches!(
            press(&choose, KeyCode::Digit2),
            Some(Screen::Photo(Photo::Sheet(None)))
        ));
        assert_eq!(old.map(|id| id.upgrade().is_some()), [true, false, true]);
        assert_eq!(book.own(), 3);
    }
}
