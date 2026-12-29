use calcite_data::{GameEvent, entity_type_id};
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_random::RandomSource;
use calcite_structures::definition::structure_tag;

use super::super::PlayListener;
use super::sounds::registered;
use super::{Held, Swing, UseOrigin, UseResult};
use crate::game::entities::create_entity;
use crate::game::entities::eye::{self, EYE_OF_ENDER};
use crate::game::play::combat::Arena;
use crate::world::clip::ClipFluid;

const LOCATED: &str = "minecraft:eye_of_ender_located";
const FRAME: &str = "minecraft:end_portal_frame";
const SEARCH_RADIUS: i32 = 100;
const LAUNCH_SOUND: &str = "minecraft:entity.ender_eye.launch";
const NEUTRAL: i32 = 6;
const PITCH_MIN: f32 = 0.33;
const PITCH_MAX: f32 = 0.5;
const PROJECTILE_SHOOT: &str = "minecraft:projectile_shoot";

impl PlayListener {
    pub(super) fn throw_ender_eye(
        &mut self,
        stack: &mut ItemStack,
        slot: EquipmentSlot,
        origin: &mut UseOrigin,
    ) -> UseResult {
        let hit = self.pov_hit(origin.shared, ClipFluid::None);
        if !hit.miss
            && origin.shared.world.levels[self.level]
                .block(hit.pos)
                .block()
                .name()
                == FRAME
        {
            return UseResult::Pass;
        }
        self.start_using_item(slot, stack);
        let structures: Vec<usize> = structure_tag(LOCATED)
            .unwrap_or_default()
            .iter()
            .copied()
            .map(usize::from)
            .collect();
        let origin_pos = self.movement.body.block_position();
        let Some((found, _)) = origin.shared.world.levels[self.level].find_nearest_map_structure(
            &structures,
            origin_pos,
            SEARCH_RADIUS,
            false,
        ) else {
            return UseResult::CONSUME;
        };
        let Some(mut entity) = entity_type_id(EYE_OF_ENDER)
            .and_then(|kind| create_entity(kind, origin.shared.next_entity_id()))
        else {
            return UseResult::CONSUME;
        };
        let [x, y, z] = self.movement.body.position;
        let area = self.bounding_box(origin.shared);
        entity.body.position = [x, y + (area.max[1] - area.min[1]) * 0.5, z];
        eye::hold(&mut entity, stack);
        eye::signal_to(&mut entity, found.map(f64::from));
        self.vibrate_on(
            GameEvent::named(PROJECTILE_SHOOT),
            entity.body.position,
            None,
        );
        self.spawn_dropped(entity, origin.commands);
        let position = self.movement.body.position;
        self.trigger(
            &mut Arena {
                commands: origin.commands,
                shared: origin.shared,
                scores: origin.scores,
            },
            |advancements, rewards| advancements.used_ender_eye(position, found, rewards),
        );
        let roll = origin.shared.world.levels[self.level].random.next_float();
        let pitch = PITCH_MIN + roll * (PITCH_MAX - PITCH_MIN);
        self.sound_for_all(
            registered(LAUNCH_SOUND),
            NEUTRAL,
            1.0,
            pitch,
            &mut origin.context(),
        );
        self.award_item_used(stack.item, origin.commands, origin.scores);
        stack.consume(1, self.has_infinite_materials());
        UseResult::Success {
            swing: Swing::Server,
            held: Held::Same,
        }
    }
}
