//! The contact sheet is the season's inventory. Retaking replaces just
//! that study's print; abandoning a roll never loses a developed image.
use super::camera::{Cell, Photo, Print};
use super::{BRASS, CASE, INK, ORANGE, PAPER, Plate, Study, label};
use crate::app::Act;
use crate::spires::Trip;
use gpu::{Paint, Rect, rgb};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Default)]
pub struct Book {
    studies: BTreeMap<Study, Arc<Plate>>,
    personal: Vec<Arc<Print>>,
}

impl Book {
    pub fn file(&mut self, trip: &Trip) {
        if let Some(print) = trip.plate() {
            self.studies.insert(print.fix.study, Arc::clone(print));
        }
    }

    pub fn has(&self, study: Study) -> bool {
        self.studies.contains_key(&study)
    }

    pub fn len(&self) -> usize {
        self.studies.len()
    }

    pub fn own(&self) -> usize {
        self.personal.len()
    }

    pub(super) fn full(&self) -> bool {
        self.own() == 3
    }

    pub(super) fn keep(&mut self, print: Arc<Print>) -> Photo {
        if self.full() {
            return Photo::Sheet(Some(print));
        }
        self.personal.push(print);
        Photo::Sheet(None)
    }

    pub fn pick(&mut self, cell: Cell, pending: Option<&Arc<Print>>) -> Option<Photo> {
        if let Some(print) = pending {
            let Cell::Field(i) = cell else { return None };
            *self.personal.get_mut(i)? = Arc::clone(print);
            return Some(Photo::Sheet(None));
        }
        self.filled(cell).then_some(Photo::Read(cell))
    }

    fn filled(&self, cell: Cell) -> bool {
        match cell {
            Cell::Field(i) => i < self.own(),
            Cell::Study(s) => self.has(s),
        }
    }

    pub(super) fn enlarge(&self, p: &mut Paint, cell: Cell) {
        match cell {
            Cell::Study(s) => {
                if let Some(plate) = self.studies.get(&s) {
                    plate.draw(p, true);
                }
            }
            Cell::Field(i) => {
                if let Some(print) = self.personal.get(i) {
                    print.draw(p, "Contact sheet   E or click to close");
                }
            }
        }
    }

    pub(super) fn sheet(
        &self,
        p: &mut Paint,
        ui: &mut ui::Ui<Act>,
        pending: Option<&Print>,
        field: bool,
    ) {
        let swapping = pending.is_some();
        let screen = p.clip();
        p.rect(screen, INK);
        let width = (screen.w / 3.28).min(screen.h * 0.55);
        let (cx, cy) = (screen.w / 2., screen.h / 2.);
        let line = (width / 180.).floor().max(1.);
        p.dot = (width / 108.).floor().max(1.);
        label(
            p,
            cx,
            cy - width * 0.775,
            if swapping {
                "CHOOSE A PRINT TO REPLACE"
            } else {
                "SOUTH   /   CONTACT SHEET"
            },
            PAPER,
        );
        p.dot = line;
        if let Some(print) = pending {
            // Compare the proof against the actual three candidates;
            // the studies are not replaceable from this screen.
            let image = Rect::new(
                cx - width * 0.59,
                cy - width * 0.65,
                width * 1.18,
                width * 0.59,
            );
            print.image(p, image);
            p.outline(image, line, BRASS);
        }
        for (i, (s, key)) in Study::ALL.into_iter().zip(['Q', 'W', 'E']).enumerate() {
            let x = cx + (i as f32 - 1.) * width * 1.04;
            for row in usize::from(swapping)..2 {
                let y = cy + (row as f32 - 1.) * width * 0.68;
                let card = Rect::new(x - width / 2., y, width, width * 0.65);
                let image = Rect::new(
                    card.x + width * 0.04,
                    y + width * 0.04,
                    width * 0.92,
                    width * 0.46,
                );
                let caption = y + width * 0.57;
                p.rect(card, PAPER);
                p.rect(image, CASE);
                let cell = if row == 0 {
                    let title = s.brief().title;
                    if let Some(plate) = self.studies.get(&s) {
                        plate.landscape(p, image);
                        label(p, x, caption, &format!("{key}   {title}"), INK);
                    } else {
                        sketch(p, image, s);
                        p.rect(image, INK.with_alpha(0.60));
                        label(p, x, caption, title, CASE);
                        ui.area(card, Act::Book);
                    }
                    Cell::Study(s)
                } else {
                    let text = if let Some(print) = self.personal.get(i) {
                        print.image(p, image);
                        if swapping {
                            "Replace"
                        } else {
                            print.date.as_str()
                        }
                    } else {
                        label(p, x, image.y + image.h / 2., "F on foot", PAPER);
                        "Unexposed"
                    };
                    label(p, x, caption, &format!("{}   {text}", i + 1), INK);
                    Cell::Field(i)
                };
                p.outline(image, line, INK);
                if self.filled(cell) {
                    ui.area(card, Act::Pick(cell));
                }
                if ui.hovered(card) {
                    p.outline(card, 2. * line, ORANGE);
                }
            }
        }
        let help = if swapping {
            "1 / 2 / 3 replace   Q back to proof"
        } else if field {
            "Click a print to enlarge   F back to field   B fieldbook   M map"
        } else {
            "B fieldbook   M map   F on foot to take your own"
        };
        label(p, cx, cy + width * 0.76, help, BRASS);
    }

    pub fn draw(&self, p: &mut Paint, ui: &mut ui::Ui<Act>, open: Option<Study>) {
        let screen = p.clip();
        p.rect(screen, INK);
        if let Some(plate) = open.and_then(|study| self.studies.get(&study)) {
            plate.draw(p, true);
            ui.area(screen, Act::Book);
            return;
        }
        let (cx, cy) = (screen.w / 2., screen.h / 2.);
        let w = (screen.w / 3.28).min(screen.h * 0.56);
        let d = (w / 190.).floor().max(1.);
        let title = (w / 116.).floor().max(1.);
        let h = w * 1.18;
        let top = cy - h * 0.46;
        p.dot = title;
        label(p, cx, top - w * 0.23, "SOUTH   /   FIELDBOOK", PAPER);
        p.dot = d;
        label(
            p,
            cx,
            top - w * 0.12,
            "1964     THREE STUDIES IN LIGHT AND DISTANCE",
            BRASS,
        );
        for (i, (study, key)) in Study::ALL.into_iter().zip(['Q', 'W', 'E']).enumerate() {
            let x = cx + (i as f32 - 1.) * w * 1.04;
            let card = Rect::new(x - w * 0.5, top, w, h);
            let image = Rect::new(card.x + w * 0.06, top + w * 0.06, w * 0.88, w * 0.44);
            p.rect(card, PAPER);
            p.outline(card.shrink(3. * d), d, rgb(0xb6a98a));
            let print = self.studies.get(&study);
            if let Some(plate) = print {
                plate.landscape(p, image);
                ui.area(image, Act::Print(study));
            } else {
                sketch(p, image, study);
                ui.area(image, Act::Launch(study));
            }
            p.outline(image, d, if ui.hovered(image) { ORANGE } else { INK });
            label(
                p,
                x,
                top + w * 0.56,
                &study.brief().region.to_uppercase(),
                rgb(0x995034),
            );
            p.dot = title;
            label(p, x, top + w * 0.66, study.brief().title, INK);
            p.dot = d;
            let note = match study {
                Study::Spires => "Ski the arc. Return to camp.",
                Study::Organ => "Stack two peaks on one wire.",
                Study::Transit => "Frame sunrise over water.",
            };
            label(p, x, top + w * 0.76, note, CASE);
            let button = |y| Rect::new(image.x, top + y * w, image.w, w * 0.12);
            p.dot = (w / 140.).floor().max(1.);
            p.rect(button(0.825), INK);
            let action = if print.is_some() { "Retake" } else { "Set out" };
            ui.button(
                p,
                button(0.825),
                &format!("{}   {action}", i + 1),
                false,
                Act::Launch(study),
            );
            if print.is_some() {
                p.rect(button(0.98), rgb(0x825424));
                ui.button(
                    p,
                    button(0.98),
                    &format!("{key}   View print"),
                    false,
                    Act::Print(study),
                );
            } else {
                p.dot = d;
                let (_, mo, day, hour, min) = crate::sky::calendar(study.brief().departure);
                label(
                    p,
                    x,
                    top + w * 1.04,
                    &format!("{mo:02} / {day:02}     {hour:02}:{min:02} UTC"),
                    CASE,
                );
            }
            p.dot = d;
        }
        ui.button(
            p,
            Rect::new(cx + w * 0.87, top - w * 0.245, w * 0.65, w * 0.13),
            "F  Contact sheet",
            false,
            Act::Contacts,
        );
        let foot = top + h + w * 0.065;
        label(
            p,
            cx,
            foot,
            "Each departure starts a new trip. Prints stay until you quit.",
            PAPER,
        );
        ui.button(
            p,
            Rect::new(cx - w * 0.3, foot + w * 0.055, w * 0.6, w * 0.1),
            "M   Back to map",
            false,
            Act::MapFromBook,
        );
    }
}

// Cut-paper diagrams of the compositions. On developing, the actual
// plate from the operator's position takes the diagram's place.
fn sketch(p: &mut Paint, r: Rect, study: Study) {
    let dawn = study == Study::Transit;
    let sky = if dawn { rgb(0x753559) } else { rgb(0x245677) };
    let edge = if dawn { rgb(0xffba64) } else { rgb(0xbbdedb) };
    p.rect_grad(r, [sky, sky, edge, edge]);
    let at = |x, y| (r.x + x * r.w, r.y + y * r.h);
    if dawn {
        p.disc(at(0.5, 0.26), r.h * 0.103, rgb(0xffdf85));
    }
    let mut peak = |x: f32, y: f32, width: f32, ink| {
        let summit = at(x, y);
        let base = at(x, 0.82);
        p.poly(&[summit, at(x - width, 0.82), base], ink);
        p.poly(&[summit, at(x + width, 0.82), base], ink.mix(PAPER, 0.52));
    };
    match study {
        Study::Spires => {
            peak(0.29, 0.16, 0.29, INK);
            peak(0.7, 0.32, 0.3, CASE);
        }
        Study::Organ => {
            peak(0.5, 0.1, 0.43, rgb(0x225583));
            peak(0.5, 0.46, 0.32, rgb(0x6fabbd));
        }
        Study::Transit => {
            peak(0.5, 0.43, 0.48, rgb(0x51304f));
            peak(0.69, 0.38, 0.28, CASE);
        }
    }
    p.rect(
        Rect::new(r.x, r.y + r.h * 0.8, r.w, r.h * 0.2),
        if dawn { INK } else { rgb(0xb9d7d4) },
    );
    if dawn {
        for k in 0..4 {
            let y = 0.81 + k as f32 * 0.05;
            let w = 0.02 + 0.01 * k as f32;
            p.line(at(0.5 - w, y), at(0.5 + w, y), p.dot, ORANGE);
        }
    }
}
