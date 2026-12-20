use calcite_data::{entry_id, tags};
use calcite_items::{ItemStack, Value};

use super::super::super::PlayListener;
use super::super::Acting;
use crate::world::maps::{map_id, post_process};

const ITEMS: &str = "minecraft:item";
const PAPER: &str = "minecraft:paper";
const EMPTY_MAP: &str = "minecraft:map";
const GLASS_PANE: &str = "minecraft:glass_pane";
const EXTENDABLE_MAPS: &str = "minecraft:extendable_maps";
const MAP_POST_PROCESSING: &str = "minecraft:map_post_processing";
const LOCK: u16 = 0;
const SCALE: u16 = 1;
const MAX_SCALE: i8 = 4;
const TAKE_RESULT: &str = "minecraft:ui.cartography_table.take_result";

fn is(stack: &ItemStack, name: &str) -> bool {
    entry_id(ITEMS, name) == Some(stack.item)
}

fn extendable(stack: &ItemStack) -> bool {
    tags()
        .get(ITEMS, EXTENDABLE_MAPS)
        .is_some_and(|members| members.contains(&stack.item))
}

fn processed(map: &ItemStack, kind: u16) -> ItemStack {
    let mut result = map.copy_with_count(1);
    result.set_component(MAP_POST_PROCESSING, Value::Enum(kind));
    result
}

fn same_stack(left: &ItemStack, right: Option<&ItemStack>) -> bool {
    right.is_some_and(|right| right.count == left.count && right.same_item_same_components(left))
}

impl PlayListener {
    pub(super) fn cartography_changed(&mut self, acting: &mut Acting) {
        let map = self.input(0).cloned();
        let additional = self.input(1).cloned();
        let result = self.menus.active().contents.result.clone();
        match (map, additional) {
            (Some(map), Some(additional)) => self.chart(&map, &additional, result.as_ref(), acting),
            _ if result.is_some() => self.set_product(None),
            _ => {}
        }
    }

    fn chart(
        &mut self,
        map: &ItemStack,
        additional: &ItemStack,
        current: Option<&ItemStack>,
        acting: &mut Acting,
    ) {
        let mut maps = acting.shared.world.maps.lock();
        let Some(data) = map_id(map).and_then(|id| maps.get(id)) else {
            return;
        };
        let (locked, scale) = (data.locked, data.scale);
        drop(maps);
        let result = if is(additional, PAPER) && extendable(map) && !locked && scale < MAX_SCALE {
            processed(map, SCALE)
        } else if is(additional, GLASS_PANE) && !locked {
            processed(map, LOCK)
        } else if is(additional, EMPTY_MAP) {
            map.copy_with_count(2)
        } else {
            self.set_product(None);
            self.broadcast_open_menu(acting);
            return;
        };
        self.broadcast_open_menu(acting);
        if !same_stack(&result, current) {
            self.set_product(Some(result));
            self.broadcast_open_menu(acting);
        }
    }

    pub(super) fn chart_product(&mut self, acting: &mut Acting) {
        let Some(mut stack) = self.menus.active().contents.result.clone() else {
            return;
        };
        post_process(&mut stack, &mut acting.shared.world.maps.lock());
        self.set_product(Some(stack));
    }

    pub(super) fn take_charted(&mut self, acting: &mut Acting) {
        let Some((pos, _)) = self.station() else {
            return;
        };
        for slot in 0..2 {
            if let Some(mut stack) = self.input(slot).cloned() {
                stack.count -= 1;
                self.set_input(slot, Some(stack), acting);
            }
        }
        self.station_sound(pos, TAKE_RESULT, true, acting);
    }
}
