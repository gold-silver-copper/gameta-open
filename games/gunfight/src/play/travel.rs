//! A one-way departure takes two fresh presses at the open road.
use super::{Play, Reads};
use crate::{
    bindings::{Action, shown},
    input::Input,
};
use gunfight_sim::{STEPS_PER_S, map::travel};

impl Play {
    pub(super) fn crossing(&mut self, input: &mut Input) -> bool {
        if self.bot || self.reads() != Reads::All || !input.pressed(Action::Interact) {
            return false;
        }
        let Some(exit) = travel::road(&self.world).filter(|r| r.near) else {
            return false;
        };
        input.take(Action::Interact);
        let route = if exit.detour_hours == 0 {
            "direct".to_owned()
        } else {
            format!("{}h detour", exit.detour_hours)
        };
        let prompt = format!(
            "{} again: {}, {route}. No return.",
            shown(Action::Interact),
            exit.destination
        );
        let now = self.world.steps;
        let confirmed = self
            .session
            .notice
            .as_ref()
            .is_some_and(|(text, until)| text == &prompt && now < *until);
        if !confirmed {
            self.session.notice = Some((prompt, now.saturating_add(4 * u64::from(STEPS_PER_S))));
            return true;
        }
        self.session.notice = None;
        // Flush any pending write and keep the departure as the recovery
        // generation. If arrival fails to save, keep it live for retry, as
        // with any other failed commit (even a late error after rename).
        if !self.save() {
            return true;
        }
        match travel::cross(&self.world) {
            Err(reason) => self.session.notice = Some((reason, now.saturating_add(240))),
            Ok(next) => {
                self.replace_world(next);
                if self.save() {
                    let arrival = format!("Entered {} / {route}", exit.destination);
                    self.session.notice = Some((arrival, self.world.steps.saturating_add(240)));
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Start;
    use gunfight_sim::{Content, content::items::Serving, needs};
    use std::{path::Path, sync::Arc};
    use window::{Button, KeyCode};

    fn street() -> Play {
        let data = Path::new(crate::ASSETS).join("data");
        let start = Start {
            seed: 12,
            theme: Some("street".into()),
            room: None,
        };
        Play::new(Arc::new(Content::load(&data).unwrap()), start, false, None).unwrap()
    }

    #[test]
    fn the_gate_quotes_the_trip_you_actually_take() {
        let mut play = street();
        let world = &mut play.world;
        let exit = travel::road(world).unwrap();
        let who = world.player.unwrap();
        world.people.get_mut(who).unwrap().at = exit.at.extend(0.0);
        let first = crate::hud::route_quote(world, &exit);
        needs::supplies(world, exit.at.extend(0.0)).unwrap();
        assert_eq!(first, crate::hud::route_quote(world, &exit));
        needs::stock(world, who).unwrap();
        let quote = crate::hud::route_quote(world, &exit).join(" ");
        assert_ne!(first.join(" "), quote);
        let price = format!("{}h detour", exit.detour_hours);
        assert!(quote.contains(&price));
        let mut input = window::Input::default();
        let key = Button::Key(KeyCode::KeyF);
        input.press(key);
        play.frame(&mut input, [1280, 720]).unwrap();
        assert!(play.session.notice.as_ref().unwrap().0.contains(&price));
        assert_ne!(play.world.steps, exit.arrival);
        input.release(key);
        input.press(key);
        play.frame(&mut input, [1280, 720]).unwrap();
        let (receipt, until) = play.session.notice.as_ref().unwrap();
        assert!(receipt.contains(&price) && *until > play.world.steps);
        assert_eq!(play.world.steps, exit.arrival);
        assert!(quote.contains(&gunfight_sim::atlas::dated(play.world.steps)));
        let who = play.world.player.unwrap();
        let water = needs::provisions(&play.world, who, Serving::Water).0;
        let food = needs::provisions(&play.world, who, Serving::Food).0;
        assert!(quote.contains(&format!("water x{water}, food x{food}")));
        for cue in needs::status(&play.world) {
            assert!(quote.contains(cue.split(" - ").next().unwrap()));
        }
    }

    #[test]
    fn leaving_takes_two_presses_and_a_stale_prompt_does_not_count() {
        let mut play = street();
        let world = &mut play.world;
        for (id, p) in world.people.iter_mut() {
            if Some(id) != world.player {
                p.health.down = true;
            }
        }
        let exit = travel::road(world).unwrap();
        world.people.get_mut(world.player.unwrap()).unwrap().at = exit.at.extend(0.0);
        let streets = world.settlement.places.len();
        let mut input = window::Input::default();
        let key = Button::Key(KeyCode::KeyF);
        let size = [1280, 720];
        input.press(key);
        play.frame(&mut input, size).unwrap();
        play.frame(&mut input, size).unwrap();
        assert_eq!(play.world.settlement.places.len(), streets);
        play.world.steps = play.session.notice.as_ref().unwrap().1;
        input.release(key);
        input.press(key);
        play.frame(&mut input, size).unwrap();
        assert_eq!(play.world.settlement.places.len(), streets);
        input.release(key);
        input.press(key);
        play.frame(&mut input, size).unwrap();
        assert_eq!(play.world.settlement.places.len(), streets * 2);
        assert!(play.changed());
    }
}
