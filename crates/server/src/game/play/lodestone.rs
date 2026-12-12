use crate::outbox::Outbox;
use calcite_items::ItemStack;
use calcite_protocol::play::Sound;
use calcite_random::RandomSource;

use super::PlayListener;
use super::block_item::Used;
use super::sight::Signal;
use crate::game::Shared;
use crate::game::compass::{is_lodestone, lock_onto};
use crate::game::sounds::{PLAYERS, sound_id};
use crate::world::blocks::Pos;
use crate::world::interaction::block_center;

const LOCK_SOUND: &str = "minecraft:item.lodestone_compass.lock";

impl PlayListener {
    pub(super) fn lock_compass(
        &mut self,
        stack: &mut ItemStack,
        pos: Pos,
        commands: &Outbox,
        shared: &Shared,
    ) -> Option<Used> {
        let level = &shared.world.levels[self.level];
        if !is_lodestone(level.block(pos)) {
            return None;
        }
        let seed = level.sound_seeds.borrow_mut().next_long();
        let sound = Sound {
            source: PLAYERS,
            position: block_center(pos),
            volume: 1.0,
            pitch: 1.0,
            seed,
        };
        self.play_sound_at(sound_id(LOCK_SOUND), &sound, false, commands);
        let infinite = self.has_infinite_materials();
        if !infinite && stack.count == 1 {
            lock_onto(stack, &level.name, pos);
            return Some(Used::Success { to_self: false });
        }
        let mut locked = stack.transmute_copy(stack.item, 1);
        stack.consume(1, infinite);
        lock_onto(&mut locked, &level.name, pos);
        if !self.add_item(&mut locked)
            && let Some(drop) = self.prepare_drop(locked, false, true, commands)
        {
            self.signal(Signal::Thrown(drop));
        }
        Some(Used::Success { to_self: false })
    }
}
