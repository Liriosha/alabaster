use calcite_items::{ItemStack, item_tag};
use calcite_protocol::Component;

use super::super::super::PlayListener;
use super::super::{Acting, Holders};
use super::Station;
use crate::log;
use crate::world::beacon::{POWER_SELECT, beacon_sound, filter_effect, validate_effects};

const PAYMENT_ITEMS: &str = "minecraft:beacon_payment_items";
const PAYMENT_SLOT: usize = 0;
const INVENTORY_START: usize = 1;
const HOTBAR_START: usize = 28;
const INVENTORY_END: usize = 37;
const NO_EFFECT: i32 = 0;
const GENERIC_DISCONNECT: &str = "multiplayer.disconnect.generic";

pub(super) fn may_place(stack: &ItemStack) -> bool {
    item_tag(PAYMENT_ITEMS).is_some_and(|items| items.contains(&stack.item))
}

fn encode(effect: Option<usize>) -> i32 {
    effect.map_or(NO_EFFECT, |effect| effect as i32 + 1)
}

fn decode(id: Option<i32>) -> Option<usize> {
    id.and_then(|id| usize::try_from(id).ok())
}

pub(in super::super) fn beacon_data(holders: &Holders, pos: crate::world::blocks::Pos) -> Vec<i32> {
    match holders.level.beacon(pos) {
        Some(beacon) => vec![
            beacon.levels,
            encode(beacon.primary),
            encode(beacon.secondary),
        ],
        None => vec![0, NO_EFFECT, NO_EFFECT],
    }
}

impl PlayListener {
    pub(super) fn beacon_moves(&self, index: usize, clicked: &ItemStack) -> (usize, usize, bool) {
        if index == PAYMENT_SLOT {
            return (INVENTORY_START, INVENTORY_END, true);
        }
        if self.input(PAYMENT_SLOT).is_none() && may_place(clicked) && clicked.count == 1 {
            return (PAYMENT_SLOT, PAYMENT_SLOT + 1, false);
        }
        match index {
            INVENTORY_START..HOTBAR_START => (HOTBAR_START, INVENTORY_END, false),
            HOTBAR_START..INVENTORY_END => (INVENTORY_START, HOTBAR_START, false),
            _ => (INVENTORY_START, INVENTORY_END, false),
        }
    }

    pub(in crate::game::play) fn set_beacon(
        &mut self,
        primary: Option<i32>,
        secondary: Option<i32>,
        acting: &mut Acting,
    ) -> Result<(), Component> {
        let Some((pos, Station::Beacon)) = self.station() else {
            return Ok(());
        };
        if !self.menu_still_valid(acting.shared) {
            return Ok(());
        }
        let (primary, secondary) = (decode(primary), decode(secondary));
        let levels = acting
            .world_level_mut()
            .beacon(pos)
            .map_or(0, |beacon| beacon.levels);
        if self.input(PAYMENT_SLOT).is_none() || !validate_effects(primary, secondary, levels) {
            let description = self.described(acting.shared);
            log::warn(&format!(
                "Player {description} tried to set invalid beacon effects"
            ));
            return Err(Component::translatable(GENERIC_DISCONNECT, Vec::new()));
        }
        let level = acting.world_level_mut();
        if level.beacon(pos).is_some_and(|beacon| beacon.beam) {
            level.play_sound(beacon_sound(POWER_SELECT), pos, 1.0, 1.0);
        }
        if let Some(beacon) = level.beacon_mut(pos) {
            beacon.primary = filter_effect(primary);
            beacon.secondary = filter_effect(secondary);
        }
        level.mark_block_entity_unsaved(pos);
        let mut effects = Vec::new();
        level.drain_events(&mut effects);
        self.apply_effects(acting.commands, effects);
        if let Some(payment) = self.menus.active_mut().contents.craft[PAYMENT_SLOT].as_mut() {
            payment.count -= 1;
        }
        let payment = self.menus.active_mut().contents.craft[PAYMENT_SLOT].take();
        self.menus.active_mut().contents.craft[PAYMENT_SLOT] =
            payment.filter(|stack| !stack.is_empty());
        Ok(())
    }
}
