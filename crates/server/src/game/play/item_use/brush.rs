use calcite_data::attribute_ids::BLOCK_INTERACTION_RANGE;
use calcite_data::{BlockState, ItemUseOnRule, item_interaction};
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_physics::BlockHitResult;
use calcite_random::RandomSource;

use super::super::PlayListener;
use super::super::block_item::Used;
use super::super::body::view_vector;
use super::super::wear::Wear;
use super::sounds::registered;
use super::{UseContext, use_duration};
use crate::game::Shared;
use crate::game::entities::projectile::clip_including_border;
use crate::physics::Aabb;
use crate::world::brushing::Brushing;
use crate::world::drops::center;
use crate::world::interaction::SOUND_SOURCE_BLOCKS;

const HANDS: [i32; 2] = [0, 1];
const STROKE_PERIOD: i32 = 10;
const STROKE_TICK: i32 = 5;
const DUST_MIN: i32 = 7;
const DUST_BOUND: i32 = 12;
const GENERIC_SOUND: &str = "minecraft:item.brush.brushing.generic";
const BRUSH_SOUNDS: [(&str, &str); 2] = [
    (
        "minecraft:suspicious_sand",
        "minecraft:item.brush.brushing.sand",
    ),
    (
        "minecraft:suspicious_gravel",
        "minecraft:item.brush.brushing.gravel",
    ),
];
const DUSTLESS: [&str; 7] = [
    "minecraft:barrier",
    "minecraft:structure_void",
    "minecraft:light",
    "minecraft:bubble_column",
    "minecraft:end_portal",
    "minecraft:end_gateway",
    "minecraft:moving_piston",
];

fn raises_dust(state: BlockState) -> bool {
    !state.is_air() && !state.is_liquid_block() && !DUSTLESS.contains(&state.block().name())
}

fn brush_sound(state: BlockState) -> &'static str {
    BRUSH_SOUNDS
        .iter()
        .find(|(block, _)| *block == state.block().name())
        .map_or(GENERIC_SOUND, |(_, sound)| sound)
}

impl PlayListener {
    pub fn set_view_pickables(&mut self, pickables: Vec<Aabb>) {
        self.item_use.pickables = pickables;
    }

    pub fn holds_brush(&self) -> bool {
        HANDS
            .into_iter()
            .any(|hand| item_interaction(self.held_in(hand).item).use_on == ItemUseOnRule::Brush)
    }

    pub fn block_interaction_range(&self) -> f64 {
        self.attributes.value(BLOCK_INTERACTION_RANGE)
    }

    fn brush_hit(&self, shared: &Shared) -> Option<BlockHitResult> {
        let from = self.eye_position(shared, true);
        let [y_rot, x_rot] = self.rotation();
        let view = view_vector(x_rot, y_rot);
        let range = self.block_interaction_range();
        let to = std::array::from_fn(|axis| from[axis] + view[axis] * range);
        let block = clip_including_border(
            &shared.world.levels[self.level],
            from,
            to,
            &self.collision_context(),
        );
        let end = if block.miss { to } else { block.location };
        if self
            .item_use
            .pickables
            .iter()
            .any(|area| area.clip(from, end).is_some())
        {
            return None;
        }
        (!block.miss).then_some(block)
    }

    pub(in crate::game::play) fn start_brushing(
        &mut self,
        stack: &ItemStack,
        slot: EquipmentSlot,
        shared: &Shared,
    ) -> Used {
        if self.brush_hit(shared).is_some() {
            self.start_using_item(slot, stack);
        }
        Used::Consume
    }

    pub(super) fn tick_brush(
        &mut self,
        stack: &ItemStack,
        remaining: i32,
        context: &mut UseContext,
    ) {
        let Some(hit) = self.brush_hit(context.shared).filter(|_| remaining >= 0) else {
            return self.stop_using_item();
        };
        let elapsed = use_duration(stack) - remaining + 1;
        if elapsed % STROKE_PERIOD == STROKE_TICK {
            self.brush_stroke(stack, &hit, context);
        }
    }

    fn brush_stroke(&mut self, stack: &ItemStack, hit: &BlockHitResult, context: &mut UseContext) {
        let level = &mut context.shared.world.levels[self.level];
        let state = level.block(hit.pos);
        if raises_dust(state) {
            let count = level.random.next_int_in_range(DUST_MIN, DUST_BOUND);
            for _ in 0..count * 2 {
                level.random.next_double();
            }
        }
        self.sound_at_for_others(
            registered(brush_sound(state)),
            SOUND_SOURCE_BLOCKS,
            center(hit.pos),
            context,
        );
        let Some(loot) =
            context.shared.world.levels[self.level].start_brush_stroke(hit.pos, hit.direction)
        else {
            return;
        };
        if let Some(loot) = loot {
            let user = self.generate_container_loot(
                &loot.table,
                context.commands,
                context.shared,
                context.scores.board,
                context.announcements,
            );
            let brushing = Brushing {
                user: &user,
                brush: stack,
            };
            context.shared.world.levels[self.level].unpack_brushable(hit.pos, &loot, &brushing);
        }
        if context.shared.world.levels[self.level].count_brush_stroke(hit.pos) {
            self.hurt_equipped(
                self.used_item_hand(),
                1,
                &mut Wear {
                    shared: context.shared,
                    commands: context.commands,
                    scores: context.scores,
                },
            );
        }
    }
}
