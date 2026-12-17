//! The last group chat. During the deal, remember where people left
//! supplies. Deliver a fragment of the conversation to each handset, then
//! forget the network: neither looting nor a change of owner edits history.

use crate::{
    ItemId, World,
    atlas::{self, Mark, Report, Sign},
    needs::{CANNED, WATER},
};
use glam::{Vec2, Vec3};

#[derive(Clone, Copy)]
struct Pin {
    at: Vec2,
    parcel: u8,
    report: Report,
}

impl Pin {
    fn street(self) -> u8 {
        self.parcel / 7
    }

    fn sent(self, step: u64) -> Mark {
        Mark {
            at: self.at,
            sign: Sign::Text {
                parcel: self.parcel,
                report: self.report,
            },
            step,
        }
    }
}

#[derive(Default)]
pub(super) struct Network {
    phones: Vec<(ItemId, Pin, usize)>,
    stock: Vec<Pin>,
}

fn report_for(name: &str) -> Option<Report> {
    Some(match name {
        CANNED => Report::Supply,
        WATER => Report::Water,
        "med.bandage" => Report::Bandages,
        "med.medkit_large" => Report::FirstAid,
        "pack.large" => Report::Pack,
        _ if atlas::capacity(name).is_some() => Report::Phone,
        _ => return None,
    })
}

impl Network {
    pub(super) fn record(
        &mut self,
        id: ItemId,
        name: &str,
        at: Vec3,
        rooms: &[Vec3],
    ) -> Result<(), String> {
        let Some(report) = report_for(name) else {
            return Ok(());
        };
        let parcel = rooms
            .chunks(3)
            .position(|room| room.contains(&at))
            .and_then(|i| u8::try_from(i).ok())
            .ok_or_else(|| format!("No address for {name} at {at}"))?;
        let pin = Pin {
            at: at.truncate(),
            parcel,
            report,
        };
        if let Some(limit) = atlas::capacity(name) {
            self.phones.push((id, pin, limit));
        } else {
            self.stock.push(pin);
        }
        Ok(())
    }

    pub(super) fn deliver(mut self, world: &mut World) -> Result<(), String> {
        // Walk east across each district in turn. A loop, so the search
        // can begin anywhere, even on a body left by an earlier player.
        self.phones.sort_by(|(_, a, _), (_, b, _)| {
            a.street().cmp(&b.street()).then(a.at.x.total_cmp(&b.at.x))
        });
        let pairs = self.phones.iter().zip(self.phones.iter().cycle().skip(1));
        for (&(id, here, limit), &(_, next, _)) in pairs {
            let mut thread = vec![next];
            // People swapped news on their own street. Prefer rarer finds,
            // distinct addresses and a different mix on each device.
            let mut options: Vec<_> = self
                .stock
                .iter()
                .copied()
                .filter(|p| p.street() == here.street() && p.parcel != here.parcel)
                .collect();
            let mut rng = seed::Rng::new(seed::mix(
                u64::from(world.seed),
                0xCA11 + u64::from(here.parcel),
            ));
            rng.shuffle(&mut options);
            options.sort_by_key(|p| !matches!(p.report, Report::Pack | Report::FirstAid));
            for pin in options {
                if thread.len() >= limit {
                    break;
                }
                if thread
                    .iter()
                    .all(|p| p.parcel != pin.parcel && p.report != pin.report)
                {
                    thread.push(pin);
                }
            }
            let item = world.items.get_mut(id).ok_or("Missing phone")?;
            item.marks = thread.into_iter().map(|p| p.sent(world.steps)).collect();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Content, checkpoint, items::Place, map};
    use std::{collections::BTreeSet, path::Path, sync::Arc};

    #[test]
    fn following_actual_pings_visits_every_phone_once_and_restores_the_same_reports() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let world = map::town(content.clone(), 17, 4).unwrap();
        let first = world
            .items
            .iter()
            .find(|(id, _)| atlas::has_texts(&world, *id))
            .unwrap()
            .0;
        let mut phone = first;
        let mut seen = BTreeSet::new();
        let mut reports = Vec::new();
        while seen.insert(phone) {
            let pins = atlas::marks(&world, phone);
            assert!(
                (2..=atlas::capacity(&world.def(phone).unwrap().id).unwrap()).contains(&pins.len())
            );
            reports.push((phone, pins.to_vec()));
            let mut next = None;
            let mut lots = BTreeSet::new();
            for m in pins {
                let Sign::Text { parcel, report } = m.sign else {
                    panic!("not a text")
                };
                assert!(lots.insert(parcel));
                let lot = world.settlement.places[usize::from(parcel)].0;
                assert!((lot - m.at).abs().max_element() <= 10.);
                let (target, _) = world.items.iter().find(|(_, item)| {
                    matches!(item.place, Place::Ground(at) if at.truncate() == m.at)
                }).unwrap();
                assert_eq!(report_for(&world.def(target).unwrap().id), Some(report));
                if report == Report::Phone {
                    assert!(next.replace(target).is_none());
                }
            }
            phone = next.unwrap();
        }
        assert_eq!(phone, first);
        assert_eq!(seen.len(), 2 * world.settlement.approaches().count());
        let mut bytes = Vec::new();
        checkpoint::write(&world, &mut bytes).unwrap();
        drop(world);
        let mut restored = checkpoint::read(content, bytes.as_slice()).unwrap();
        for (id, pins) in &reports {
            assert_eq!(atlas::marks(&restored, *id), pins);
        }
        let who = restored.player.unwrap();
        let paper = atlas::readable(&restored, who)[0];
        let pin = reports[0].1[0];
        assert!(atlas::mark(&mut restored, who, paper, pin.at, pin.sign).is_err());
        restored.items.get_mut(paper).unwrap().marks.push(pin);
        assert!(!atlas::valid_marks(&restored, paper));
    }
}
