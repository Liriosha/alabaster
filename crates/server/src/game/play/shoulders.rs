use calcite_nbt::Compound;
use calcite_random::RandomSource;

use super::PlayListener;
use super::sight::Signal;
use crate::game::Shared;
use crate::game::entities::Entities;
use crate::game::entities::mob::{
    PARROT, imitate_nearby_mobs, parrot_ambient_sound, parrot_pitch, shoulder_variant,
};
use crate::outbox::Outbox;

const SIDES: [&str; 2] = ["ShoulderEntityLeft", "ShoulderEntityRight"];
const SETTLE_TICKS: i64 = 20;
const AMBIENT_ODDS: i32 = 200;
const RESPAWN_HEIGHT: f32 = 0.7;
const MAX_FALL: f64 = 0.5;
const AMBIENT_VOLUME: f32 = 1.0;
const PEACEFUL: u8 = 0;

pub struct ShoulderRespawn {
    pub kind: usize,
    pub tag: Compound,
    pub owner: u128,
    pub position: [f64; 3],
    pub described: String,
}

impl PlayListener {
    fn shoulder(&self, side: usize) -> Option<&Compound> {
        self.carried
            .kept()
            .compound(SIDES[side])
            .filter(|tag| !tag.is_empty())
    }

    fn set_shoulder(&mut self, side: usize, tag: Option<Compound>) {
        self.entity_data
            .set_shoulder_parrot(side, tag.as_ref().and_then(shoulder_variant));
        let kept = self.carried.kept_mut();
        match tag {
            Some(tag) => {
                kept.insert(SIDES[side].to_owned(), calcite_nbt::Tag::Compound(tag));
            }
            None => {
                kept.remove(SIDES[side]);
            }
        }
    }

    pub(super) fn refresh_shoulder_parrots(&mut self) {
        for side in 0..SIDES.len() {
            let variant = self.shoulder(side).and_then(shoulder_variant);
            self.entity_data.set_shoulder_parrot(side, variant);
        }
    }

    pub fn can_take_shoulder_entity(&self) -> bool {
        self.vehicle().is_none()
            && self.movement.body.on_ground
            && !self.in_water()
            && !self.timers.in_powder_snow
    }

    pub fn has_free_shoulder(&self) -> bool {
        (0..SIDES.len()).any(|side| self.shoulder(side).is_none())
    }

    pub fn set_entity_on_shoulder(&mut self, tag: Compound, game_time: i64) -> bool {
        if !self.can_take_shoulder_entity() {
            return false;
        }
        let Some(side) = (0..SIDES.len()).find(|&side| self.shoulder(side).is_none()) else {
            return false;
        };
        self.set_shoulder(side, Some(tag));
        self.timers.shoulder_sat_at = game_time;
        true
    }

    pub fn remove_entities_on_shoulder(&mut self, shared: &Shared) {
        if self.timers.shoulder_sat_at + SETTLE_TICKS >= shared.world.levels[self.level].game_time()
        {
            return;
        }
        for side in 0..SIDES.len() {
            if let Some(tag) = self.shoulder(side).cloned() {
                self.respawn_entity_on_shoulder(&tag, shared);
            }
            self.set_shoulder(side, None);
        }
    }

    fn respawn_entity_on_shoulder(&mut self, tag: &Compound, shared: &Shared) {
        let Some(kind) = tag.string("id").and_then(calcite_data::entity_type_id) else {
            return;
        };
        let [x, y, z] = self.movement.body.position;
        let position = [x, y + f64::from(RESPAWN_HEIGHT), z];
        let respawn = ShoulderRespawn {
            kind,
            tag: tag.clone(),
            owner: self.uuid(),
            position,
            described: self.described(shared),
        };
        self.signal(Signal::Respawned(Box::new(respawn)));
        self.defer_own_packets();
    }

    pub(super) fn handle_shoulder_entities(
        &mut self,
        commands: &Outbox,
        shared: &Shared,
        store: &Entities,
    ) {
        for side in 0..SIDES.len() {
            self.play_shoulder_ambient_sound(side, commands, shared, store);
        }
        let leaves = self.movement.body.fall_distance > MAX_FALL
            || self.in_water()
            || self.abilities.flying()
            || self.is_sleeping()
            || self.timers.in_powder_snow;
        if leaves {
            self.remove_entities_on_shoulder(shared);
        }
    }

    fn play_shoulder_ambient_sound(
        &mut self,
        side: usize,
        commands: &Outbox,
        shared: &Shared,
        store: &Entities,
    ) {
        let Some(tag) = self.shoulder(side) else {
            return;
        };
        if tag.boolean("Silent").unwrap_or(false) {
            return;
        }
        let parrot = tag.string("id") == Some(PARROT);
        if self.random.next_int_bounded(AMBIENT_ODDS) != 0 || !parrot {
            return;
        }
        let level = &shared.world.levels[self.level];
        let able = self.alive() && !self.entity_data.silent();
        let area = self.bounding_box(shared);
        let imitated = level
            .random
            .draw_shared(|random| imitate_nearby_mobs(able, store, &area, random));
        if let Some((sound, pitch)) = imitated {
            self.play_sound_to_all(
                sound,
                crate::game::entities::mob::PARROT_IMITATION_VOLUME,
                pitch,
                commands,
                shared,
            );
            return;
        }
        let peaceful = shared.difficulty() == PEACEFUL;
        let sound = parrot_ambient_sound(&mut self.random, peaceful);
        let pitch = parrot_pitch(&mut self.random);
        self.play_sound_to_all(sound, AMBIENT_VOLUME, pitch, commands, shared);
    }
}
