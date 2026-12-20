use super::{HopperView, set_speed_modifier};
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::goals::{AvoidEntityGoal, MoveToBlock, PanicGoal};
use crate::mob::Threats;
use crate::selector::Goal;

const RAID_SPEED: f64 = 0.7f32 as f64;
const RAID_RANGE: i32 = 16;
const RAID_LOOK_SPEED: f32 = 10.0;
const RAIDED_CARROT_TICKS: i32 = 40;
const RAID_PAUSE: i32 = 10;
const RAID_VERTICAL_SEARCH: i32 = 1;
const RECALCULATE_TICKS: i32 = 40;
const CENTER: f64 = 0.5;

pub struct HopperPanicGoal {
    panic: PanicGoal,
    speed_modifier: f64,
}

impl HopperPanicGoal {
    pub fn new(speed_modifier: f64) -> HopperPanicGoal {
        HopperPanicGoal {
            panic: PanicGoal::new(speed_modifier),
            speed_modifier,
        }
    }
}

impl<C: HopperView> Goal<C> for HopperPanicGoal {
    fn debug_name(&self) -> &'static str {
        "RabbitPanicGoal"
    }

    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.panic)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.panic.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.panic.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.panic.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.panic, mob);
    }

    fn tick(&mut self, mob: &mut C) {
        set_speed_modifier(mob, self.speed_modifier);
    }

    fn panics(&self) -> bool {
        true
    }
}

pub struct HopperAvoidGoal {
    avoid: AvoidEntityGoal,
}

impl HopperAvoidGoal {
    pub fn new(
        threats: Threats,
        max_dist: f32,
        walk_speed_modifier: f64,
        sprint_speed_modifier: f64,
    ) -> HopperAvoidGoal {
        HopperAvoidGoal {
            avoid: AvoidEntityGoal::new(
                threats,
                max_dist,
                walk_speed_modifier,
                sprint_speed_modifier,
            ),
        }
    }
}

impl<C: HopperView> Goal<C> for HopperAvoidGoal {
    fn debug_name(&self) -> &'static str {
        "RabbitAvoidEntityGoal"
    }

    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.avoid)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.hops_ref().evil && self.avoid.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.avoid.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.avoid.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        self.avoid.stop(mob);
    }

    fn tick(&mut self, mob: &mut C) {
        self.avoid.tick(mob);
    }
}

pub struct RaidGardenGoal {
    base: MoveToBlock,
    wants_to_raid: bool,
    can_raid: bool,
}

impl Default for RaidGardenGoal {
    fn default() -> RaidGardenGoal {
        RaidGardenGoal {
            base: MoveToBlock::new(RAID_SPEED, RAID_RANGE, RAID_VERTICAL_SEARCH),
            wants_to_raid: false,
            can_raid: false,
        }
    }
}

fn valid_target<C: HopperView>(
    mob: &C,
    block: [i32; 3],
    wants_to_raid: bool,
    can_raid: &mut bool,
) -> bool {
    if mob.supports_crops(block) && wants_to_raid && !*can_raid {
        let [x, y, z] = block;
        if mob.ripe_carrot([x, y + 1, z]) {
            *can_raid = true;
            return true;
        }
    }
    false
}

impl<C: HopperView> Goal<C> for RaidGardenGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Jump])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if self.base.next_start_tick <= 0 {
            if !mob.mob_griefing() {
                return false;
            }
            self.can_raid = false;
            self.wants_to_raid = mob.hops_ref().wants_more_food();
        }
        let wants_to_raid = self.wants_to_raid;
        let can_raid = &mut self.can_raid;
        self.base.can_use(mob, |mob, block| {
            valid_target(mob, block, wants_to_raid, can_raid)
        })
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        if !self.can_raid {
            return false;
        }
        let valid = valid_target(mob, self.base.block, self.wants_to_raid, &mut self.can_raid);
        self.base.within_tries() && valid
    }

    fn start(&mut self, mob: &mut C) {
        self.base.start(mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let [x, y, z] = self.base.block;
        self.base
            .tick(mob, [x, y + 1, z], |ticks| ticks % RECALCULATE_TICKS == 0);
        let max_x_rot = mob.body().max_head_x_rot() as f32;
        let wanted = [
            f64::from(x) + CENTER,
            f64::from(y + 1),
            f64::from(z) + CENTER,
        ];
        mob.controls()
            .look
            .set_look_at_with(wanted, RAID_LOOK_SPEED, max_x_rot);
        if !self.base.reached_target {
            return;
        }
        let crops = [x, y + 1, z];
        if self.can_raid
            && let Some(age) = mob.carrot_age(crops)
        {
            mob.raid_carrot(crops, age);
            mob.hops().more_carrot_ticks = RAIDED_CARROT_TICKS;
        }
        self.can_raid = false;
        self.base.next_start_tick = RAID_PAUSE;
    }
}
