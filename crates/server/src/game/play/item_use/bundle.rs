use calcite_items::{EquipmentSlot, ItemStack};
use calcite_random::RandomSource;

use super::super::PlayListener;
use super::super::advancements::Broadcast;
use super::super::sight::Signal;
use super::sounds::{BLOCK_CENTER, registered};
use super::{Held, Swing, UseContext, UseResult, use_duration};
use crate::crash_report::{TICKING_ENTITY, crash};
use crate::game::sounds::PLAYERS;

pub const REMOVE_ONE: &str = "minecraft:item.bundle.remove_one";
pub const INSERT: &str = "minecraft:item.bundle.insert";
pub const INSERT_FAIL: &str = "minecraft:item.bundle.insert_fail";
const DROP_CONTENTS: &str = "minecraft:item.bundle.drop_contents";
const BUNDLE_VOLUME: f32 = 0.8;
const PITCH_MIN: f32 = 0.8;
const PITCH_SPREAD: f32 = 0.4;
const TICKS_AFTER_FIRST_THROW: i32 = 10;
const TICKS_BETWEEN_THROWS: i32 = 2;

impl PlayListener {
    pub(super) fn open_bundle(&mut self, stack: &ItemStack, slot: EquipmentSlot) -> UseResult {
        self.start_using_item(slot, stack);
        UseResult::Success {
            swing: Swing::Predicted,
            held: Held::Hand,
        }
    }

    pub(super) fn tick_bundle(
        &mut self,
        stack: &ItemStack,
        remaining: i32,
        context: &mut UseContext,
    ) {
        let duration = use_duration(stack);
        if remaining == duration
            || remaining < duration - TICKS_AFTER_FIRST_THROW
                && remaining % TICKS_BETWEEN_THROWS == 0
        {
            self.drop_bundle_content(context);
        }
    }

    fn bundle_pitch(&self, context: &mut UseContext) -> f32 {
        PITCH_MIN + context.shared.world.levels[self.level].random.next_float() * PITCH_SPREAD
    }

    fn drop_bundle_content(&mut self, context: &mut UseContext) {
        let hand = self.used_item_hand();
        let Some(mut stack) = self.inventory.item_by_slot(hand).cloned() else {
            return;
        };
        let Some(mut bundle) = stack.bundle().filter(|bundle| !bundle.is_empty()) else {
            return;
        };
        let Some(removed) = bundle
            .remove_one()
            .unwrap_or_else(|thrown| crash(TICKING_ENTITY, thrown.to_owned()))
        else {
            return;
        };
        let pitch = self.bundle_pitch(context);
        self.sound_for_others(
            registered(REMOVE_ONE),
            PLAYERS,
            BUNDLE_VOLUME,
            pitch,
            context,
        );
        if let Err(thrown) = stack.set_bundle(bundle) {
            crash(TICKING_ENTITY, thrown.to_owned());
        }
        let item = stack.item;
        self.inventory.set_item_by_slot(hand, Some(stack));
        let (dropped, count) = (removed.item, removed.count);
        if let Some(drop) = self.prepare_drop(removed, true, true, context.commands) {
            self.signal(Signal::Thrown(drop));
            self.award_drop(dropped, count, context.commands, context.scores);
        }
        let pitch = self.bundle_pitch(context);
        let position = self
            .movement
            .body
            .position
            .map(|axis| axis.floor() + BLOCK_CENTER);
        let placed = self.placed_sound(
            registered(DROP_CONTENTS),
            PLAYERS,
            position,
            BUNDLE_VOLUME,
            pitch,
            context,
        );
        self.signal(Signal::Own(placed.packet.clone()));
        self.signal(Signal::Announce(Broadcast::Sound(placed)));
        self.signal(Signal::UsedAfterSpawn(item));
    }
}
