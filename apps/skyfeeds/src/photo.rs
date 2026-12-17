//! Aircraft photos from Planespotters.net's public photo API, under its
//! terms (planespotters.net/photo/api):
//! - the photographer is credited in text next to the image, and the image
//!   leads to the photo's page (`Photo::link`, unchanged) in one obvious
//!   action: the app opens it when the photo is clicked or Enter pressed;
//! - requests carry a User-Agent with a contact URL or email: SKYWATCH's
//!   [`CONTACT`] unless the person running the app sets their own
//!   (`SKYWATCH_CONTACT`, or the app's settings); without one photos are
//!   off;
//! - the API's JSON may be cached up to 24 hours (it is, on disk);
//! - the image itself is fetched by the app that shows it and only held in
//!   memory while it is shown: never written to disk, dropped once the app
//!   stops asking for it ([`SHOWN_FOR`]).

use crate::lookup::Answer;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub const API: &str = "https://api.planespotters.net/pub/photos/hex";
/// SKYWATCH's contact for the User-Agent (its owner's public GitHub
/// profile), used unless another is set.
pub const CONTACT: &str = "https://github.com/gold-silver-copper/gameta-open";
/// The JSON answer's longest life, by the terms.
pub const JSON_LIFE: f64 = 86_400.0;
/// A photo not asked for in this long is no longer shown: dropped.
pub const SHOWN_FOR: f64 = 30.0;

/// A thumbnail and whose it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    /// The JPEG as fetched (420 x 280 or so).
    pub jpeg_bytes: Vec<u8>,
    /// "Photo: Wolfgang Kaiser / Planespotters.net": show it next to the
    /// image.
    pub credit: String,
    /// The photo's page: open it when the photo is clicked.
    pub link: String,
}

/// The API's answer: (thumbnail URL, page link, photographer); none for
/// no photo.
pub fn parse(bytes: &[u8]) -> Result<Option<(String, String, String)>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("planespotters: {e}"))?;
    let photos = v
        .get("photos")
        .and_then(Value::as_array)
        .ok_or("planespotters: no photos list")?;
    let Some(p) = photos.first() else {
        return Ok(None);
    };
    let s = |ptr: &str| p.pointer(ptr).and_then(Value::as_str).map(str::to_string);
    let thumb = s("/thumbnail_large/src")
        .or_else(|| s("/thumbnail/src"))
        .ok_or("planespotters: no thumbnail")?;
    let link = s("/link").ok_or("planespotters: no link")?;
    let who = s("/photographer").unwrap_or_else(|| "unknown photographer".into());
    Ok(Some((thumb, link, who)))
}

/// The photos asked for, each with when it was last asked.
#[derive(Debug, Default)]
pub struct Photos {
    have: HashMap<u32, (f64, Answer<Photo>)>,
    pub queue: VecDeque<u32>,
}

impl Photos {
    /// `hex`'s photo; asked for (newest question first) if not had.
    pub fn get(&mut self, hex: u32, now: f64) -> Answer<Photo> {
        match self.have.get_mut(&hex) {
            Some((t, a)) => {
                *t = now;
                a.clone()
            }
            None => {
                if !self.queue.contains(&hex) {
                    self.queue.push_front(hex);
                    self.queue.truncate(8);
                }
                Answer::Pending
            }
        }
    }

    pub fn answer(&mut self, hex: u32, now: f64, a: Answer<Photo>) {
        self.have.insert(hex, (now, a));
    }

    /// Drops what is no longer shown.
    pub fn sweep(&mut self, now: f64) {
        self.have.retain(|_, (t, _)| now - *t < SHOWN_FOR);
    }

    pub fn len(&self) -> usize {
        self.have.len()
    }

    pub fn is_empty(&self) -> bool {
        self.have.is_empty()
    }
}

/// The credit line for `photographer`.
pub fn credit(photographer: &str) -> String {
    format!("Photo: {photographer} / Planespotters.net")
}

/// `Answer::Known` of a photo.
pub fn known(jpeg_bytes: Vec<u8>, link: String, photographer: &str) -> Answer<Photo> {
    Answer::Known(Arc::new(Photo {
        jpeg_bytes,
        credit: credit(photographer),
        link,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_reads() {
        let (thumb, link, who) = parse(include_bytes!("../samples/planespotters.json"))
            .unwrap()
            .unwrap();
        assert!(thumb.ends_with("_280.jpg"), "the larger thumbnail");
        assert!(link.starts_with("https://www.planespotters.net/photo/2005786/"));
        assert_eq!(credit(&who), "Photo: Wolfgang Kaiser / Planespotters.net");
        assert_eq!(parse(br#"{"photos":[]}"#).unwrap(), None);
        assert!(parse(br#"{"error":"no"}"#).is_err());
    }

    /// A photo is held while it is asked for, and dropped once not.
    #[test]
    fn photos_are_held_only_while_shown() {
        let mut p = Photos::default();
        assert_eq!(p.get(7, 0.0), Answer::Pending);
        assert_eq!(p.queue.front(), Some(&7));
        p.queue.clear();
        p.answer(7, 1.0, known(vec![1, 2], "l".into(), "Ann"));
        for t in [10.0, 20.0, 30.0] {
            p.sweep(t);
            assert!(p.get(7, t).known().is_some(), "still shown at {t}");
        }
        p.sweep(30.0 + SHOWN_FOR + 1.0);
        assert!(p.is_empty());
    }
}
