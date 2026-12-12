use std::collections::HashMap;

use calcite_random::RandomSource;

use super::{
    BeeView, base_can_use, bottom_center, closer_than, flower_retry, pathfind_randomly_towards,
    too_far,
};
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::selector::{Goal, adjusted_tick_delay};

const MAX_TRAVELLING_TICKS: i32 = 2400;
const GO_TO_KNOWN_FLOWER_AFTER: i32 = 600;
const KNOWN_FLOWER_REACHED: i32 = 2;
const MIN_POLLINATION_TICKS: i32 = 400;
const MAX_POLLINATING_TICKS: i32 = 600;
const ARRIVAL_THRESHOLD: f64 = 0.1;
const POSITION_CHANGE_CHANCE: i32 = 25;
const SPEED_MODIFIER: f64 = 0.35f32 as f64;
const HOVER_HEIGHT: f64 = 0.6f32 as f64;
const HOVER_POS_OFFSET: f32 = 0.333_333_34;
const FLOWER_SEARCH_RADIUS: i32 = 5;
const APPROACH_SPEED: f64 = 1.2f32 as f64;
const KEEP_POLLINATING_CHANCE: f32 = 0.2;
const SOUND_CHANCE: f32 = 0.05;
const SOUND_GAP: i32 = 60;
const UNREACHABLE_TICKS: i64 = 600;
const AFTER_POLLINATION_COOLDOWN: i32 = 200;
const NEAR_FLOWER: f64 = 1.0;

fn distance([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> f64 {
    let [dx, dy, dz] = [ax - bx, ay - by, az - bz];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[derive(Default)]
pub struct BeePollinateGoal {
    successful_pollinating_ticks: i32,
    last_sound_played_tick: i32,
    hover_pos: Option<[f64; 3]>,
    pollinating_ticks: i32,
    unreachable_flowers: HashMap<[i32; 3], i64>,
}

impl BeePollinateGoal {
    fn pollinated_long_enough(&self) -> bool {
        self.successful_pollinating_ticks > MIN_POLLINATION_TICKS
    }

    fn find_nearby_flower<C: BeeView>(&mut self, mob: &mut C) -> Option<[i32; 3]> {
        let mut kept = HashMap::new();
        let game_time = mob.game_time();
        let mut found = None;
        for flower in mob.bee_flowers(FLOWER_SEARCH_RADIUS) {
            let until = self
                .unreachable_flowers
                .get(&flower)
                .copied()
                .unwrap_or(i64::MIN);
            if game_time < until {
                kept.insert(flower, until);
                continue;
            }
            if mob.create_path_reaches(flower, 1) {
                found = Some(flower);
                break;
            }
            kept.insert(flower, game_time + UNREACHABLE_TICKS);
        }
        self.unreachable_flowers = kept;
        found
    }

    fn usable<C: BeeView>(&mut self, mob: &mut C) -> bool {
        if mob.bee().flower_cooldown > 0 || mob.has_nectar() || mob.raining() {
            return false;
        }
        match self.find_nearby_flower(mob) {
            Some(flower) => {
                mob.bee_mut().saved_flower_pos = Some(flower);
                mob.move_to(flower.map(|axis| f64::from(axis) + 0.5), APPROACH_SPEED);
                true
            }
            None => {
                let cooldown = flower_retry(mob.random());
                mob.bee_mut().flower_cooldown = cooldown;
                false
            }
        }
    }

    fn continuable<C: BeeView>(&self, mob: &mut C) -> bool {
        if !mob.bee().pollinating || mob.bee().saved_flower_pos.is_none() || mob.raining() {
            return false;
        }
        !self.pollinated_long_enough() || mob.random().next_float() < KEEP_POLLINATING_CHANCE
    }

    fn set_wanted_pos<C: BeeView>(&self, mob: &mut C) {
        if let Some(hover) = self.hover_pos {
            mob.controls()
                .movement
                .set_wanted_position(hover, SPEED_MODIFIER);
        }
    }

    fn offset<C: BeeView>(mob: &mut C) -> f64 {
        f64::from((mob.random().next_float() * 2.0 - 1.0) * HOVER_POS_OFFSET)
    }

    fn hover<C: BeeView>(&mut self, mob: &mut C, flower: [f64; 3]) {
        let hover = *self.hover_pos.get_or_insert(flower);
        let arrived = distance(mob.body().position(), hover) <= ARRIVAL_THRESHOLD;
        if !arrived && self.pollinating_ticks > MAX_POLLINATING_TICKS {
            return drop_flower(mob);
        }
        let mut set_wanted = true;
        if arrived {
            if mob.random().next_int_bounded(POSITION_CHANGE_CHANCE) == 0 {
                let x = flower[0] + Self::offset(mob);
                let z = flower[2] + Self::offset(mob);
                self.hover_pos = Some([x, flower[1], z]);
                mob.stop_navigation();
            } else {
                set_wanted = false;
            }
            let (body, controls) = mob.parts();
            controls.look.set_look_at(body, flower);
        }
        if set_wanted {
            self.set_wanted_pos(mob);
        }
        self.successful_pollinating_ticks += 1;
        if mob.random().next_float() < SOUND_CHANCE
            && self.successful_pollinating_ticks > self.last_sound_played_tick + SOUND_GAP
        {
            self.last_sound_played_tick = self.successful_pollinating_ticks;
            mob.pollinate_sound();
        }
    }
}

fn drop_flower<C: BeeView>(mob: &mut C) {
    let cooldown = flower_retry(mob.random());
    let bee = mob.bee_mut();
    bee.saved_flower_pos = None;
    bee.flower_cooldown = cooldown;
}

impl<C: BeeView> Goal<C> for BeePollinateGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, |mob| self.usable(mob))
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, |mob| self.continuable(mob))
    }

    fn start(&mut self, mob: &mut C) {
        self.successful_pollinating_ticks = 0;
        self.pollinating_ticks = 0;
        self.last_sound_played_tick = 0;
        mob.bee_mut().pollinating = true;
        mob.bee_mut().ticks_without_nectar = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        if self.pollinated_long_enough() {
            mob.set_has_nectar(true);
        }
        mob.bee_mut().pollinating = false;
        mob.stop_navigation();
        mob.bee_mut().flower_cooldown = AFTER_POLLINATION_COOLDOWN;
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(saved) = mob.bee().saved_flower_pos else {
            return;
        };
        self.pollinating_ticks += 1;
        if self.pollinating_ticks > MAX_POLLINATING_TICKS {
            drop_flower(mob);
            mob.bee_mut().pollinating = false;
            mob.bee_mut().flower_cooldown = AFTER_POLLINATION_COOLDOWN;
            return;
        }
        let [x, y, z] = bottom_center(saved);
        let flower = [x, y + HOVER_HEIGHT, z];
        if distance(flower, mob.body().position()) > NEAR_FLOWER {
            self.hover_pos = Some(flower);
            self.set_wanted_pos(mob);
        } else {
            self.hover(mob, flower);
        }
    }
}

#[derive(Default)]
pub struct BeeGoToKnownFlowerGoal;

fn wants_known_flower<C: BeeView>(mob: &mut C) -> bool {
    let Some(flower) = mob.bee().saved_flower_pos else {
        return false;
    };
    mob.home().is_none()
        && mob.bee().ticks_without_nectar > GO_TO_KNOWN_FLOWER_AFTER
        && !closer_than(mob, flower, KNOWN_FLOWER_REACHED)
}

impl<C: BeeView> Goal<C> for BeeGoToKnownFlowerGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, wants_known_flower)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, wants_known_flower)
    }

    fn start(&mut self, mob: &mut C) {
        mob.bee_mut().flower_travelling_ticks = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        mob.bee_mut().flower_travelling_ticks = 0;
        mob.stop_navigation();
        mob.reset_max_visited_nodes_multiplier();
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(flower) = mob.bee().saved_flower_pos else {
            return;
        };
        mob.bee_mut().flower_travelling_ticks += 1;
        if mob.bee().flower_travelling_ticks > adjusted_tick_delay(false, MAX_TRAVELLING_TICKS) {
            return drop_flower(mob);
        }
        if mob.navigation_in_progress() {
            return;
        }
        if too_far(mob, flower) {
            drop_flower(mob);
        } else {
            pathfind_randomly_towards(mob, flower);
        }
    }
}

pub struct ValidateFlowerGoal {
    last_validate_tick: i64,
}

impl Default for ValidateFlowerGoal {
    fn default() -> ValidateFlowerGoal {
        ValidateFlowerGoal {
            last_validate_tick: -1,
        }
    }
}

impl<C: BeeView> Goal<C> for ValidateFlowerGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        base_can_use(mob, |mob| {
            mob.game_time()
                > self.last_validate_tick + i64::from(mob.bee().validate_flower_cooldown)
        })
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        if let Some(flower) = mob.bee().saved_flower_pos
            && mob.loaded(flower)
            && !mob.attracts_bees(flower)
        {
            drop_flower(mob);
        }
        self.last_validate_tick = mob.game_time();
    }
}
