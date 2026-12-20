use calcite_random::RandomSource;

use super::stroll::RandomStrollGoal;
use crate::combat::CombatView;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::selector::{Goal, adjusted_tick_delay, reduced_tick_delay};

const MERGE_INTERVAL: i32 = 10;
const MERGE_SPEED: f64 = 1.0;
const WAKE_DELAY: i32 = 20;
const WAKE_VERTICAL: i32 = 5;
const WAKE_HORIZONTAL: i32 = 10;
const DIRECTIONS: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

pub trait SilverfishView: CombatView {
    fn mob_griefing(&self) -> bool;

    fn look_for_friends(&self) -> i32;

    fn set_look_for_friends(&mut self, ticks: i32);

    fn is_infested(&self, block: [i32; 3]) -> bool;

    fn wake_friend(&mut self, block: [i32; 3], griefing: bool);

    fn is_host_block(&self, block: [i32; 3]) -> bool;

    fn merge_into(&mut self, block: [i32; 3]);
}

pub fn notify_hurt(look_for_friends: i32) -> i32 {
    if look_for_friends == 0 {
        adjusted_tick_delay(false, WAKE_DELAY)
    } else {
        look_for_friends
    }
}

fn next_offset(offset: i32) -> i32 {
    i32::from(offset <= 0) - offset
}

fn offsets(limit: i32) -> impl Iterator<Item = i32> {
    std::iter::successors(Some(0), |&offset| Some(next_offset(offset)))
        .take_while(move |offset| (-limit..=limit).contains(offset))
}

#[derive(Default)]
pub struct SilverfishWakeUpFriendsGoal;

impl SilverfishWakeUpFriendsGoal {
    fn wake<C: SilverfishView>(mob: &mut C) {
        let [x, y, z] = mob.body().block_position();
        for y_off in offsets(WAKE_VERTICAL) {
            for x_off in offsets(WAKE_HORIZONTAL) {
                for z_off in offsets(WAKE_HORIZONTAL) {
                    let block = [x + x_off, y + y_off, z + z_off];
                    if !mob.is_infested(block) {
                        continue;
                    }
                    let griefing = mob.mob_griefing();
                    mob.wake_friend(block, griefing);
                    if mob.random().next_boolean() {
                        return;
                    }
                }
            }
        }
    }
}

impl<C: SilverfishView> Goal<C> for SilverfishWakeUpFriendsGoal {
    fn flags(&self) -> Flags {
        Flags::default()
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.look_for_friends() > 0
    }

    fn tick(&mut self, mob: &mut C) {
        let left = mob.look_for_friends() - 1;
        mob.set_look_for_friends(left);
        if left <= 0 {
            SilverfishWakeUpFriendsGoal::wake(mob);
        }
    }
}

pub struct SilverfishMergeWithStoneGoal {
    stroll: RandomStrollGoal,
    selected: Option<[i32; 3]>,
    do_merge: bool,
}

impl Default for SilverfishMergeWithStoneGoal {
    fn default() -> SilverfishMergeWithStoneGoal {
        SilverfishMergeWithStoneGoal {
            stroll: RandomStrollGoal::with(MERGE_SPEED, MERGE_INTERVAL, true),
            selected: None,
            do_merge: false,
        }
    }
}

fn merge_block<C: SilverfishView>(mob: &C, [dx, dy, dz]: [i32; 3]) -> [i32; 3] {
    let [x, y, z] = mob.body().position();
    [
        x.floor() as i32 + dx,
        (y + 0.5).floor() as i32 + dy,
        z.floor() as i32 + dz,
    ]
}

impl<C: SilverfishView> Goal<C> for SilverfishMergeWithStoneGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.target().is_some() || !mob.navigation_done() {
            return false;
        }
        if mob.mob_griefing()
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(MERGE_INTERVAL))
                == 0
        {
            let direction =
                DIRECTIONS[mob.random().next_int_bounded(DIRECTIONS.len() as i32) as usize];
            self.selected = Some(direction);
            if mob.is_host_block(merge_block(mob, direction)) {
                self.do_merge = true;
                return true;
            }
        }
        self.do_merge = false;
        self.stroll.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !self.do_merge && self.stroll.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        if !self.do_merge {
            self.stroll.start(mob);
            return;
        }
        let Some(direction) = self.selected else {
            return;
        };
        let block = merge_block(mob, direction);
        if mob.is_host_block(block) {
            mob.merge_into(block);
        }
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.stroll, mob);
    }
}
