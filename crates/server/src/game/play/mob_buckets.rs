use crate::outbox::Outbox;
use calcite_items::ItemStack;
use calcite_protocol::play::Sound;
use calcite_random::RandomSource;

use super::PlayListener;
use super::sight::Signal;
use crate::game::Shared;
use crate::game::entities::mob::{self, SpawnReason};
use crate::game::spawn_eggs::{Hatching, create_placed};
use crate::world::interaction::block_center;

const NEUTRAL: i32 = 6;

impl PlayListener {
    pub(super) fn play_empty_fish_sound(
        &mut self,
        shared: &Shared,
        event: u32,
        pos: [i32; 3],
        commands: &Outbox,
    ) {
        let seed = shared.world.levels[self.level]
            .sound_seeds
            .borrow_mut()
            .next_long();
        let sound = Sound {
            source: NEUTRAL,
            position: block_center(pos),
            volume: 1.0,
            pitch: 1.0,
            seed,
        };
        self.play_sound_at(event, &sound, true, commands);
    }

    pub(super) fn release_bucket_mob(
        &mut self,
        stack: &ItemStack,
        kind: usize,
        pos: [i32; 3],
        shared: &mut Shared,
    ) {
        let id = shared.next_entity_id();
        let Some(mut entity) = create_placed(
            stack,
            kind,
            (pos, true, false),
            (&mut shared.world, self.level, id),
            SpawnReason::Bucket,
        ) else {
            return;
        };
        mob::load_bucket_data(&mut entity, stack);
        self.signal(Signal::Hatched(Box::new(Hatching {
            entity,
            spawn_pos: pos,
            source: self.vibration_source(),
            egg: None,
        })));
    }
}
