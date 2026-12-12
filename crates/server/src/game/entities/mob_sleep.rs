use calcite_ai::brain::keys::LAST_WOKEN;
use calcite_data::entity_data_ids::LIVING_ENTITY_SLEEPING_POS_ID;
use calcite_protocol::play::EntityValue;

use super::data::STANDING;
use super::entity::Entity;
use super::tick::Effect;
use crate::game::Game;
use crate::world::World;
use crate::world::beds::{bed_facing, bed_kind};
use crate::world::respawn::rise_from_bed;

pub const SLEEPING: i32 = 2;
const BED_HEIGHT_ADJUSTMENT: f64 = 0.125;

pub fn bed_position([x, y, z]: [i32; 3], height: f64) -> [f64; 3] {
    [
        f64::from(x) + 0.5,
        f64::from(y) + height + BED_HEIGHT_ADJUSTMENT,
        f64::from(z) + 0.5,
    ]
}

pub fn sleeping_value(bed: Option<[i32; 3]>) -> EntityValue {
    let serializer = i32::from(calcite_data::data_serializers::OPTIONAL_BLOCK_POS);
    match bed {
        Some(bed) => {
            EntityValue::PresentBlockPos(serializer, calcite_protocol::play::pack_position(bed))
        }
        None => EntityValue::Empty(serializer),
    }
}

impl Game {
    pub(super) fn mob_start_sleeping(&mut self, level: usize, id: i32, bed: [i32; 3]) {
        let world = &mut self.shared.world.levels[level];
        let Some(height) = world.sleep_height(world.block(bed), bed) else {
            return;
        };
        self.stop_entity_riding(level, id);
        let world = &mut self.shared.world.levels[level];
        world.set_bed_occupied(bed, true);
        if let Some(entity) = self.entities[level].get_mut(id) {
            entity.body.position = bed_position(bed, height);
            entity.body.delta = [0.0; 3];
            entity.body.needs_sync = true;
            entity.data.set_pose(SLEEPING);
            entity
                .data
                .set(LIVING_ENTITY_SLEEPING_POS_ID, sleeping_value(Some(bed)));
        }
        self.send_level_events(level);
    }

    pub(super) fn mob_leave_bed(&mut self, level: usize, bed: [i32; 3], destroyed: bool) {
        let world = &mut self.shared.world.levels[level];
        world.set_bed_occupied(bed, false);
        if destroyed {
            world.destroy_straw_bed(bed);
        }
        self.send_level_events(level);
    }
}

pub fn is_sleeping(entity: &Entity) -> bool {
    if super::mob::fauna::is_fox(entity) {
        return super::mob::fauna::fox_asleep(entity);
    }
    super::mob::sleeping_pos_of(&entity.data).is_some()
}

pub fn wake(entity: &mut Entity, world: &World, level: usize, effects: &mut Vec<Effect>) {
    if !is_sleeping(entity) {
        return;
    }
    let place = &world.levels[level];
    if let Some(bed) = super::mob::sleeping_pos_of(&entity.data)
        && place.has_chunk_at(bed)
        && let Some(kind) = bed_kind(place.block(bed))
    {
        let state = place.block(bed);
        let destroyed = place.bed_behavior(kind, bed).destroy_on_leave;
        effects.push(Effect::LeaveBed(bed, destroyed));
        let arrival = rise_from_bed(
            world,
            level,
            (bed, destroyed),
            (bed_facing(state), entity.body.rotation[0]),
            entity.type_size(),
        );
        entity.body.position = arrival.position;
        entity.body.rotation = [arrival.yaw, 0.0];
    }
    entity.data.set_pose(STANDING);
    entity
        .data
        .set(LIVING_ENTITY_SLEEPING_POS_ID, sleeping_value(None));
    if let Some(mind) = super::mob::villager_mind_mut(entity) {
        mind.memories.set(LAST_WOKEN, place.game_time());
    }
}
