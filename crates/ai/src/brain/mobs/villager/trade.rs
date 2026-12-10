use crate::brain::behavior::{Conditions, Task};
use crate::brain::behaviors::{entity_tracker, lock_gaze_and_walk_to_each_other};
use crate::brain::keys::{INTERACTION_TARGET, LOOK_TARGET, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{MemoryStatus, WalkTarget};

use super::social::{
    HeldSeen, OfferFace, SocialView, has_excess_food, remembered, target_is_valid,
    throw_half_stack, wants_more_food,
};

const TRADE_DISTANCE_SQR: f64 = 5.0;
const TRADE_SPEED: f32 = 0.5;
const TRADE_CLOSE_ENOUGH: i32 = 2;
const WHEAT_KEEP: i32 = 32;
const SHOW_DISTANCE_SQR: f64 = 17.0;
const STARTING_LOOK_TIME: i32 = 40;
const MAX_LOOK_TIME: i32 = 900;
const CYCLE_TICKS: i32 = 40;
const HELD_DROP_CHANCE: f32 = 0.085;
const SHOWN_DROP_CHANCE: f32 = 0.0;
const FOLLOW_DISTANCE_SQR: f64 = 16.0;
const FOLLOW_CLOSE_ENOUGH: i32 = 2;

fn distance_sqr<C: SocialView>(mob: &C, target: i32) -> Option<f64> {
    mob.living(target)
        .map(|living| living.glimpse.distance_to_sqr(mob.position()))
}

const TRADE: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::InteractionTarget, MemoryStatus::ValuePresent),
    (MemoryKind::VisibleMobs, MemoryStatus::ValuePresent),
];

#[derive(Default)]
pub struct TradeWithVillager {
    trades: Vec<u32>,
}

impl TradeWithVillager {
    fn throw_to<C: SocialView>(&self, mob: &mut C, target: i32) {
        let Some(at) = mob.living(target).map(|living| living.glimpse.position) else {
            return;
        };
        let profession = mob.facts().profession;
        let farmer = mob.farmer(profession);
        let mine = mob.pantry(mob.me());
        let theirs = mob.pantry(target);
        let hungry = theirs.as_ref().is_some_and(wants_more_food);
        if mine.as_ref().is_some_and(has_excess_food) && (farmer || hungry) {
            throw_half_stack(mob, |stack| stack.nutrition.is_some(), at);
        }
        let wheat = mob.wheat();
        let wheat_count: i32 = mob.pantry(mob.me()).map_or(0, |pantry| {
            pantry
                .stacks
                .iter()
                .flatten()
                .filter(|stack| stack.item == wheat)
                .map(|stack| stack.count)
                .sum()
        });
        if farmer && wheat_count > WHEAT_KEEP {
            throw_half_stack(mob, |stack| stack.item == wheat, at);
        }
        let holds_trade = mob.pantry(mob.me()).is_some_and(|pantry| {
            pantry
                .stacks
                .iter()
                .flatten()
                .any(|stack| stack.count > 0 && self.trades.contains(&stack.item))
        });
        if !self.trades.is_empty() && holds_trade {
            throw_half_stack(mob, |stack| self.trades.contains(&stack.item), at);
        }
    }
}

impl<C: SocialView> Task<C> for TradeWithVillager {
    fn entry_condition(&self) -> &Conditions {
        &TRADE
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        let villager = mob.social_kinds().villager;
        target_is_valid(mob, INTERACTION_TARGET, villager)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        self.check_extra_start_conditions(mob)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        let target =
            remembered(mob, INTERACTION_TARGET).expect("the entry condition holds a target");
        lock_gaze_and_walk_to_each_other(mob, target, TRADE_SPEED, TRADE_CLOSE_ENOUGH);
        let mine = mob.requested_items(mob.facts().profession);
        let theirs = mob
            .villager(target)
            .map(|(facts, _)| mob.requested_items(facts.profession))
            .unwrap_or_default();
        self.trades = theirs
            .into_iter()
            .filter(|item| !mine.contains(item))
            .collect();
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        let Some(target) = remembered(mob, INTERACTION_TARGET) else {
            return;
        };
        if distance_sqr(mob, target).is_none_or(|distance| distance > TRADE_DISTANCE_SQR) {
            return;
        }
        lock_gaze_and_walk_to_each_other(mob, target, TRADE_SPEED, TRADE_CLOSE_ENOUGH);
        mob.gossip_with(target, time);
        self.throw_to(mob, target);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().erase(MemoryKind::InteractionTarget);
    }
}

const SHOW: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::InteractionTarget, MemoryStatus::ValuePresent)];

#[derive(Clone, Copy)]
struct PlayerStack {
    item: Option<u32>,
    selected: u8,
    off: Option<u32>,
    used_up: bool,
}

impl PlayerStack {
    fn of(held: HeldSeen) -> PlayerStack {
        PlayerStack {
            item: held.main,
            selected: held.selected,
            off: held.off,
            used_up: false,
        }
    }

    fn read(&mut self, held: HeldSeen) -> Option<u32> {
        let swapped_to_off_hand = held.off == self.item && self.off != self.item;
        if self.item.is_some()
            && held.main.is_none()
            && held.selected == self.selected
            && !swapped_to_off_hand
        {
            self.used_up = true;
        }
        if self.used_up { None } else { self.item }
    }
}

pub struct ShowTradesToPlayer<S> {
    player_item: Option<PlayerStack>,
    awaiting: Option<(PlayerStack, u32)>,
    display: Vec<S>,
    cycle: i32,
    index: usize,
    look_time: i32,
}

impl<S> Default for ShowTradesToPlayer<S> {
    fn default() -> ShowTradesToPlayer<S> {
        ShowTradesToPlayer {
            player_item: None,
            awaiting: None,
            display: Vec::new(),
            cycle: 0,
            index: 0,
            look_time: 0,
        }
    }
}

impl<S: Clone> ShowTradesToPlayer<S> {
    fn look_at_target<C: SocialView<Shown = S>>(mob: &mut C) -> i32 {
        let target = remembered(mob, INTERACTION_TARGET)
            .expect("showing trades needs an interaction target");
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(target, true));
        target
    }

    fn find_items_to_display<C: SocialView<Shown = S>>(
        &mut self,
        mob: &mut C,
        player: i32,
    ) -> bool {
        let held = mob.held_by(player);
        let current = held.main;
        if self
            .player_item
            .as_mut()
            .is_some_and(|stack| stack.read(held) == current)
        {
            return true;
        }
        self.display.clear();
        self.player_item = Some(PlayerStack::of(held));
        let Some(item) = current else {
            return true;
        };
        let Some(offers) = mob.offers() else {
            self.awaiting = Some((PlayerStack::of(held), item));
            return false;
        };
        self.update_display_items(mob, offers, item);
        true
    }

    fn update_display_items<C: SocialView<Shown = S>>(
        &mut self,
        mob: &mut C,
        offers: Vec<OfferFace<S>>,
        item: u32,
    ) {
        self.display = offers
            .into_iter()
            .filter(|offer| {
                !offer.out_of_stock && (offer.cost_a == item || offer.cost_b == Some(item))
            })
            .map(|offer| offer.result)
            .collect();
        if let Some(first) = self.display.first() {
            self.look_time = MAX_LOOK_TIME;
            mob.hold_in_main_hand(Some(first), SHOWN_DROP_CHANCE);
        }
    }

    fn finish_tick<C: SocialView<Shown = S>>(&mut self, mob: &mut C) {
        if self.display.is_empty() {
            mob.hold_in_main_hand(None, HELD_DROP_CHANCE);
            self.look_time = self.look_time.min(STARTING_LOOK_TIME);
        } else {
            self.display_cycling_items(mob);
        }
        self.look_time -= 1;
    }

    fn display_cycling_items<C: SocialView<Shown = S>>(&mut self, mob: &mut C) {
        if self.display.len() < 2 {
            return;
        }
        self.cycle += 1;
        if self.cycle < CYCLE_TICKS {
            return;
        }
        self.index += 1;
        self.cycle = 0;
        if self.index > self.display.len() - 1 {
            self.index = 0;
        }
        mob.hold_in_main_hand(Some(&self.display[self.index]), SHOWN_DROP_CHANCE);
    }
}

impl<S: Clone, C: SocialView<Shown = S>> Task<C> for ShowTradesToPlayer<S> {
    fn entry_condition(&self) -> &Conditions {
        &SHOW
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        let Some(target) = remembered(mob, INTERACTION_TARGET) else {
            return false;
        };
        let player = mob.social_kinds().player;
        let Some(living) = mob.living(target) else {
            return false;
        };
        living.kind == player
            && mob.alive()
            && living.glimpse.alive
            && !mob.baby()
            && living.glimpse.distance_to_sqr(mob.position()) <= SHOW_DISTANCE_SQR
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        self.check_extra_start_conditions(mob)
            && self.look_time > 0
            && mob.memories().has(MemoryKind::InteractionTarget)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        Self::look_at_target(mob);
        self.cycle = 0;
        self.index = 0;
        self.look_time = STARTING_LOOK_TIME;
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let target = Self::look_at_target(mob);
        if self.find_items_to_display(mob, target) {
            self.finish_tick(mob);
        }
    }

    fn resume(&mut self, mob: &mut C) {
        let Some((stack, item)) = self.awaiting.take() else {
            return;
        };
        let Some(offers) = mob.offers() else {
            return;
        };
        self.player_item = Some(stack);
        self.update_display_items(mob, offers, item);
        self.finish_tick(mob);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().erase(MemoryKind::InteractionTarget);
        mob.hold_in_main_hand(None, HELD_DROP_CHANCE);
        self.player_item = None;
        self.awaiting = None;
    }
}

const FOLLOW: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
];

pub struct LookAndFollowTradingPlayerSink {
    speed: f32,
}

impl LookAndFollowTradingPlayerSink {
    pub fn new(speed: f32) -> LookAndFollowTradingPlayerSink {
        LookAndFollowTradingPlayerSink { speed }
    }

    fn follow_player<C: SocialView>(&self, mob: &mut C) {
        let Some(player) = mob.trading_player() else {
            return;
        };
        mob.memories_mut().set(
            WALK_TARGET,
            WalkTarget {
                target: entity_tracker(player, false),
                speed: self.speed,
                close_enough: FOLLOW_CLOSE_ENOUGH,
            },
        );
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(player, true));
    }
}

impl<C: SocialView> Task<C> for LookAndFollowTradingPlayerSink {
    fn entry_condition(&self) -> &Conditions {
        &FOLLOW
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        let Some(player) = mob.trading_player() else {
            return false;
        };
        mob.alive()
            && !mob.touching_water()
            && !mob.hurt_recently()
            && distance_sqr(mob, player).is_some_and(|distance| distance <= FOLLOW_DISTANCE_SQR)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        self.check_extra_start_conditions(mob)
    }

    fn times_out(&self) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        self.follow_player(mob);
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        self.follow_player(mob);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.memories_mut().erase(MemoryKind::LookTarget);
    }
}
