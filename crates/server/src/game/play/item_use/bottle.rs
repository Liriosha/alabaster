use std::sync::LazyLock;

use calcite_data::GameEvent;
use calcite_items::{ItemStack, Patch};

use super::super::PlayListener;
use super::sounds::registered;
use super::{UseOrigin, UseResult, filled_use};
use crate::game::play::Followup;
use crate::game::sounds::NEUTRAL;
use crate::world::clip::ClipFluid;
use crate::world::fluids::FLUID_PICKUP;
use crate::world::game_events::Context;
use crate::world::interaction::water_bottle;

const BOTTLE_FILL: &str = "minecraft:item.bottle.fill";
const BOTTLE_FILL_DRAGONBREATH: &str = "minecraft:item.bottle.fill_dragonbreath";

static DRAGON_BREATH: LazyLock<u32> = LazyLock::new(|| {
    calcite_data::registry("minecraft:item")
        .and_then(|items| items.id_of("minecraft:dragon_breath"))
        .expect("vanilla has dragon's breath") as u32
});

impl PlayListener {
    pub(super) fn fill_bottle(
        &mut self,
        stack: &mut ItemStack,
        origin: &mut UseOrigin,
    ) -> UseResult {
        if let Some(cloud) = origin.dragon_breath {
            return self.bottle_dragon_breath(stack, cloud, origin);
        }
        let hit = self.pov_hit(origin.shared, ClipFluid::SourceOnly);
        if hit.miss || !self.may_interact(origin.shared, hit.pos) {
            return UseResult::Pass;
        }
        let level = &origin.shared.world.levels[self.level];
        if !level.block(hit.pos).fluid().is_water() {
            return UseResult::Pass;
        }
        self.sound_for_others(
            registered(BOTTLE_FILL),
            NEUTRAL,
            1.0,
            1.0,
            &mut origin.context(),
        );
        let source = Some(self.vibration_source());
        origin.shared.world.levels[self.level].block_game_event(
            FLUID_PICKUP,
            hit.pos,
            Context::of(source, None),
        );
        self.award_item_used(stack.item, origin.commands, origin.scores);
        let filled = self.filled_result(
            stack.clone(),
            water_bottle(),
            origin.commands,
            origin.followups,
        );
        filled_use(filled, stack)
    }

    fn bottle_dragon_breath(
        &mut self,
        stack: &mut ItemStack,
        cloud: i32,
        origin: &mut UseOrigin,
    ) -> UseResult {
        self.sound_for_all(
            registered(BOTTLE_FILL_DRAGONBREATH),
            NEUTRAL,
            1.0,
            1.0,
            &mut origin.context(),
        );
        let source = Some(self.vibration_source());
        let position = self.position();
        origin.shared.world.levels[self.level].game_event(
            GameEvent::named(FLUID_PICKUP),
            position,
            Context::of(source, None),
        );
        origin.followups.push(Followup::BottleBreath {
            cloud,
            used: stack.clone(),
        });
        self.award_item_used(stack.item, origin.commands, origin.scores);
        let breath = ItemStack::new(*DRAGON_BREATH, 1, Patch::default());
        let filled = self.filled_result(stack.clone(), breath, origin.commands, origin.followups);
        filled_use(filled, stack)
    }
}
