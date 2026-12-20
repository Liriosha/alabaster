use calcite_random::RandomSource;

use super::dolphin::DolphinView;
use super::random_pos::pos_towards;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::selector::{Goal, adjusted_tick_delay};

const TREASURE_AIR: i32 = 100;
const TREASURE_REACHED: f64 = 4.0;
const NEXT_POS_CLOSE: f64 = 12.0;
const TREASURE_SPEED: f64 = 1.3;
const TREASURE_EVENT: u8 = 38;
const TREASURE_EVENT_INTERVAL: i32 = 80;
const NARROW_SPREAD: f64 = std::f32::consts::FRAC_PI_8 as f64;
const WIDE_SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;
const LOOK_EXTRA: i32 = 20;
const ITEM_SPEED: f64 = 1.2f32 as f64;
const ITEM_COOLDOWN: i32 = 100;

pub trait DolphinPlayView: DolphinView {
    fn got_fish(&self) -> bool;

    fn set_got_fish(&mut self, got_fish: bool);

    fn treasure_pos(&self) -> Option<[i32; 3]>;

    fn set_treasure_pos(&mut self, treasure: [i32; 3]);

    fn locate_treasure(&mut self) -> Option<[i32; 3]>;

    fn broadcast_event(&mut self, event: u8);

    fn water_pathfindable(&self, block: [i32; 3]) -> bool;

    fn allowed_items(&self) -> Vec<i32>;

    fn holds_item(&self) -> bool;

    fn drop_held_item(&mut self) -> bool;

    fn play_sound(&mut self);

    fn navigation_target(&self) -> Option<[i32; 3]>;
}

fn center_distance_sqr([x, y, z]: [i32; 3], [px, py, pz]: [f64; 3]) -> f64 {
    let [dx, dy, dz] = [
        f64::from(x) + 0.5 - px,
        f64::from(y) + 0.5 - py,
        f64::from(z) + 0.5 - pz,
    ];
    dx * dx + dy * dy + dz * dz
}

fn closer_to_center_than(block: [i32; 3], position: [f64; 3], distance: f64) -> bool {
    center_distance_sqr(block, position) < distance * distance
}

#[derive(Default)]
pub struct DolphinSwimToTreasureGoal {
    stuck: bool,
}

impl DolphinSwimToTreasureGoal {
    fn reached<C: DolphinPlayView>(mob: &C, [x, _, z]: [i32; 3]) -> bool {
        let position = mob.body().position();
        let level = [x, position[1].floor() as i32, z];
        closer_to_center_than(level, position, TREASURE_REACHED)
    }

    fn close_to_next_pos<C: DolphinPlayView>(mob: &C) -> bool {
        mob.navigation_target().is_some_and(|target| {
            closer_to_center_than(target, mob.body().position(), NEXT_POS_CLOSE)
        })
    }

    fn next_pos<C: DolphinPlayView>(mob: &mut C, treasure: [f64; 3]) -> Option<[f64; 3]> {
        let next = pos_towards(mob, 16, 1, treasure, NARROW_SPREAD)
            .or_else(|| pos_towards(mob, 8, 4, treasure, WIDE_SPREAD))?;
        let block = next.map(|axis| axis.floor() as i32);
        if mob.is_water(block) && mob.water_pathfindable(block) {
            return Some(next);
        }
        pos_towards(mob, 8, 5, treasure, WIDE_SPREAD)
    }
}

impl<C: DolphinPlayView> Goal<C> for DolphinSwimToTreasureGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn is_interruptable(&self) -> bool {
        false
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.got_fish() && mob.air_supply() >= TREASURE_AIR
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        mob.treasure_pos().is_some_and(|treasure| {
            !Self::reached(mob, treasure) && !self.stuck && mob.air_supply() >= TREASURE_AIR
        })
    }

    fn start(&mut self, mob: &mut C) {
        self.stuck = false;
        mob.stop_navigation();
        match mob.locate_treasure() {
            Some(treasure) => {
                mob.set_treasure_pos(treasure);
                mob.broadcast_event(TREASURE_EVENT);
            }
            None => self.stuck = true,
        }
    }

    fn stop(&mut self, mob: &mut C) {
        if mob
            .treasure_pos()
            .is_none_or(|treasure| Self::reached(mob, treasure) || self.stuck)
        {
            mob.set_got_fish(false);
        }
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(treasure) = mob.treasure_pos() else {
            return;
        };
        if !Self::close_to_next_pos(mob) && !mob.navigation_done() {
            return;
        }
        let towards = treasure.map(|axis| f64::from(axis) + 0.5);
        let Some(next) = Self::next_pos(mob, towards) else {
            self.stuck = true;
            return;
        };
        let y_max = (mob.body().max_head_y_rot() + LOOK_EXTRA) as f32;
        let x_max = mob.body().max_head_x_rot() as f32;
        mob.controls().look.set_look_at_with(next, y_max, x_max);
        mob.move_to(next, TREASURE_SPEED);
        if mob
            .level_random()
            .next_int_bounded(adjusted_tick_delay(false, TREASURE_EVENT_INTERVAL))
            == 0
        {
            mob.broadcast_event(TREASURE_EVENT);
        }
    }
}

#[derive(Default)]
pub struct DolphinMoveToItemGoal {
    cooldown: i32,
}

fn move_to_first_item<C: DolphinPlayView>(mob: &mut C) -> bool {
    let Some(&item) = mob.allowed_items().first() else {
        return false;
    };
    mob.move_to_entity(item, ITEM_SPEED);
    true
}

impl<C: DolphinPlayView> Goal<C> for DolphinMoveToItemGoal {
    fn debug_name(&self) -> &'static str {
        "MoveToItemGoal"
    }

    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.cooldown <= mob.tick_count() && !mob.allowed_items().is_empty()
    }

    fn stop(&mut self, mob: &mut C) {
        if mob.drop_held_item() {
            self.cooldown = mob.tick_count() + mob.random().next_int_bounded(ITEM_COOLDOWN);
        }
    }

    fn start(&mut self, mob: &mut C) {
        if move_to_first_item(mob) {
            mob.play_sound();
        }
        self.cooldown = 0;
    }

    fn tick(&mut self, mob: &mut C) {
        move_to_first_item(mob);
    }
}

#[derive(Default)]
pub struct DolphinPlayWithItemsGoal;

impl<C: DolphinPlayView> Goal<C> for DolphinPlayWithItemsGoal {
    fn debug_name(&self) -> &'static str {
        "PlayWithItemsGoal"
    }

    fn flags(&self) -> Flags {
        Flags::of(&[])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.holds_item()
    }

    fn stop(&mut self, mob: &mut C) {
        mob.drop_held_item();
    }

    fn tick(&mut self, mob: &mut C) {
        mob.drop_held_item();
    }
}
