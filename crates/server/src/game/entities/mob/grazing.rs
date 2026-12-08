use calcite_ai::{Grazed, GrazerView};
use calcite_data::tags;
use calcite_protocol::play;

use super::view::MobCtx;
use crate::game::entities::tick::Effect;

const BLOCK_REGISTRY: &str = "minecraft:block";
const EDIBLE_FOR_SHEEP: &str = "minecraft:edible_for_sheep";
const GRASS_BLOCK: &str = "minecraft:grass_block";
const EAT_EVENT: u8 = 10;

impl GrazerView for MobCtx<'_> {
    fn edible(&self, block: [i32; 3]) -> bool {
        let state = self.me.world.block_state(self.me.level, block);
        tags()
            .get(BLOCK_REGISTRY, EDIBLE_FOR_SHEEP)
            .is_some_and(|blocks| blocks.contains(&u32::from(state.block().id())))
    }

    fn grass(&self, block: [i32; 3]) -> bool {
        self.me
            .world
            .block_state(self.me.level, block)
            .block()
            .name()
            == GRASS_BLOCK
    }

    fn start_eating(&mut self) {
        self.effects
            .push(Effect::ToTrackers(play::entity_event(self.id, EAT_EVENT)));
    }

    fn graze(&mut self, block: [i32; 3], grazed: Grazed) {
        self.effects.push(Effect::Graze(block, grazed));
    }
}
