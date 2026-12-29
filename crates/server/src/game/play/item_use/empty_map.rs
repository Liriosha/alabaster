use calcite_items::ItemStack;

use super::super::PlayListener;
use super::super::sight::Signal;
use super::sounds::registered;
use super::{Held, Swing, UseOrigin, UseResult};
use crate::world::maps::{NewMap, create_map};

const TAKE_SOUND: &str = "minecraft:ui.cartography_table.take_result";
const PLAYERS: i32 = 7;

impl PlayListener {
    pub(super) fn use_empty_map(
        &mut self,
        stack: &mut ItemStack,
        origin: &mut UseOrigin,
    ) -> UseResult {
        if !self.has_infinite_materials() {
            stack.count -= 1;
        }
        self.award_item_used(stack.item, origin.commands, origin.scores);
        let spot = (self.entity_id, self.movement.body.position);
        self.entity_sound_for_all(registered(TAKE_SOUND), PLAYERS, spot, &mut origin.context());
        let [x, _, z] = self.movement.body.position.map(|axis| axis.floor() as i32);
        let new = NewMap {
            origin: [x, z],
            scale: 0,
            tracking_position: true,
            unlimited_tracking: false,
            dimension: &origin.shared.world.levels[self.level].name,
        };
        let map = create_map(&mut origin.shared.world.maps.lock(), new);
        if stack.is_empty() {
            return UseResult::Success {
                swing: Swing::Predicted,
                held: Held::To(map),
            };
        }
        let mut added = map.clone();
        if !self.add_item(&mut added)
            && let Some(drop) = self.prepare_drop(map, false, false, origin.commands)
        {
            self.signal(Signal::Thrown(drop));
        }
        UseResult::Success {
            swing: Swing::Predicted,
            held: Held::Same,
        }
    }
}
