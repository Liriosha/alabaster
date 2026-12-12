use calcite_ai::Glimpse;
use calcite_ai::brain::sensors::ItemSeer;

use super::view::{MobCtx, entity_glimpse};
use crate::game::entities::entity::Behavior;
use crate::world::interaction::within_bounds;

impl MobCtx<'_> {
    pub(super) fn block_within_border(&self, [x, _, z]: [i32; 3]) -> bool {
        within_bounds(
            &self.me.world.levels[self.me.level].border,
            f64::from(x),
            f64::from(z),
        )
    }
}

impl ItemSeer for MobCtx<'_> {
    fn items_near(&self, inflate: [f64; 3]) -> Vec<Glimpse> {
        let area = self.nearby_box(inflate);
        self.store
            .search(&area)
            .into_iter()
            .filter_map(|id| self.store.get(id))
            .filter(|entity| {
                matches!(entity.behavior, Behavior::Item(_))
                    && entity.bounding_box().intersects(&area)
            })
            .map(entity_glimpse)
            .collect()
    }

    fn wants_to_pick_up(&self, item: i32) -> bool {
        let Some(Behavior::Item(item)) = self.store.get(item).map(|entity| &entity.behavior) else {
            return false;
        };
        if super::nether::piglin_seeing(self) {
            return super::nether::piglin_wants_item(self, &item.stack);
        }
        if super::nether::brute_seeing(self) {
            return super::nether::brute_wants_to_pick_up(&item.stack);
        }
        match self.allay.as_deref() {
            Some(allay) => {
                let griefing = self
                    .me
                    .world
                    .rules
                    .boolean(calcite_data::game_rule_ids::MOB_GRIEFING);
                super::allay::wants_to_pick_up(
                    allay,
                    self.equipment.get(calcite_items::EquipmentSlot::MainHand),
                    griefing,
                    &item.stack,
                )
            }
            None => match self.villager.as_deref() {
                Some(villager) => {
                    super::villager::wants_to_pick_up(villager, self.data, &item.stack)
                }
                None => (self.loot_rule)(&item.stack),
            },
        }
    }

    fn can_pick_up_loot(&self) -> bool {
        match self.allay {
            Some(_) => {
                !super::allay::cooling_down(self.mind.as_deref().map(|mind| &mind.memories))
                    && self
                        .equipment
                        .get(calcite_items::EquipmentSlot::MainHand)
                        .is_some()
            }
            None => self.can_pick_up_loot,
        }
    }

    fn within_border(&self, block: [i32; 3]) -> bool {
        self.block_within_border(block)
    }
}
