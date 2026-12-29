use calcite_data::{item_interaction, registry};
use calcite_items::{EquipmentSlot, ItemStack};

use super::super::PlayListener;
use super::super::wear::Wear;
use super::{Held, Swing, UseOrigin, UseResult};
use crate::game::entities::mob;

const ITEMS: &str = "minecraft:item";
const FISHING_ROD: &str = "minecraft:fishing_rod";

impl PlayListener {
    pub(super) fn steer_with(
        &mut self,
        stack: &mut ItemStack,
        slot: EquipmentSlot,
        origin: &mut UseOrigin,
    ) -> UseResult {
        let Some(steering) = item_interaction(stack.item).steering else {
            return UseResult::Pass;
        };
        let boosted = origin.steered.as_deref_mut().is_some_and(|vehicle| {
            vehicle.kind as i32 == steering.entity_type && mob::boost(vehicle)
        });
        if !boosted {
            self.award_item_used(stack.item, origin.commands, origin.scores);
            return UseResult::Pass;
        }
        self.hurt_and_break(
            stack,
            steering.damage,
            slot,
            &mut Wear {
                shared: origin.shared,
                commands: origin.commands,
                scores: origin.scores,
            },
        );
        if !stack.is_empty() {
            return UseResult::Success {
                swing: Swing::Server,
                held: Held::Same,
            };
        }
        let rod = registry(ITEMS)
            .and_then(|items| items.id_of(FISHING_ROD))
            .expect("vanilla has fishing rods") as u32;
        let mut replacement = stack.transmute_copy(rod, 1);
        if replacement.is_damageable() {
            replacement.set_damage_value(0);
        }
        UseResult::Success {
            swing: Swing::Server,
            held: Held::To(replacement),
        }
    }
}
