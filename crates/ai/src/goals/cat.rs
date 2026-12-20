use super::archery::look_at_rotation;
use super::move_to_block::MoveToBlock;
use super::tamable::TamableView;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::Glimpse;
use crate::selector::{Goal, reduced_tick_delay};

const SIT_SEARCH: i32 = 8;
const SIT_VERTICAL_SEARCH: i32 = 1;
const LIE_VERTICAL_SEARCH: i32 = 6;
const LIE_VERTICAL_START: i32 = -2;
const LIE_START_DELAY: i32 = 40;
const RECALCULATE_TICKS: i32 = 40;
const RELAX_RANGE_SQR: f64 = 100.0;
const RELAX_SPEED: f64 = 1.100_000_023_841_858;
const ON_BED_SQR: f64 = 2.5;
const ON_BED_TICKS: i32 = 16;
const RELAX_LOOK: f32 = 45.0;
const GIFT_SLEEP: i32 = 100;

pub trait CatView: TamableView {
    fn lying(&self) -> bool;

    fn set_lying(&mut self, lying: bool);

    fn can_sit_on(&self, block: [i32; 3]) -> bool;

    fn can_lie_on(&self, block: [i32; 3]) -> bool;
}

fn above([x, y, z]: [i32; 3]) -> [i32; 3] {
    [x, y + 1, z]
}

fn recalculate(try_ticks: i32) -> bool {
    try_ticks % RECALCULATE_TICKS == 0
}

pub struct CatSitOnBlockGoal {
    seek: MoveToBlock,
}

impl CatSitOnBlockGoal {
    pub fn new(speed_modifier: f64) -> CatSitOnBlockGoal {
        CatSitOnBlockGoal {
            seek: MoveToBlock::new(speed_modifier, SIT_SEARCH, SIT_VERTICAL_SEARCH),
        }
    }
}

impl<C: CatView> Goal<C> for CatSitOnBlockGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Jump])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.tame() && !mob.ordered_to_sit() && self.seek.can_use(mob, C::can_sit_on)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.seek.within_tries() && mob.can_sit_on(self.seek.block)
    }

    fn start(&mut self, mob: &mut C) {
        self.seek.start(mob);
        mob.set_in_sitting_pose(false);
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_in_sitting_pose(false);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        self.seek.tick(mob, above(self.seek.block), recalculate);
        mob.set_in_sitting_pose(self.seek.reached_target);
    }
}

pub struct CatLieOnBlockGoal {
    seek: MoveToBlock,
}

impl CatLieOnBlockGoal {
    pub fn new(speed_modifier: f64, search_range: i32) -> CatLieOnBlockGoal {
        CatLieOnBlockGoal {
            seek: MoveToBlock::new(speed_modifier, search_range, LIE_VERTICAL_SEARCH)
                .starting_vertically_at(LIE_VERTICAL_START),
        }
    }

    fn seek_can_use<C: CatView>(&mut self, mob: &mut C) -> bool {
        if self.seek.next_start_tick > 0 {
            self.seek.next_start_tick -= 1;
            return false;
        }
        self.seek.next_start_tick = LIE_START_DELAY;
        self.seek.find_nearest_block(mob, C::can_lie_on)
    }
}

impl<C: CatView> Goal<C> for CatLieOnBlockGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Jump, Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.tame() && !mob.ordered_to_sit() && !mob.lying() && self.seek_can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.seek.within_tries() && mob.can_lie_on(self.seek.block)
    }

    fn start(&mut self, mob: &mut C) {
        self.seek.start(mob);
        mob.set_in_sitting_pose(false);
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_lying(false);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        self.seek.tick(mob, above(self.seek.block), recalculate);
        mob.set_in_sitting_pose(false);
        if !self.seek.reached_target {
            mob.set_lying(false);
        } else if !mob.lying() {
            mob.set_lying(true);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sleeper {
    pub glimpse: Glimpse,
    pub sleeping: bool,
    pub sleep_timer: i32,
}

pub trait RelaxerView: CatView {
    fn owner_player(&self) -> Option<Sleeper>;

    fn sleeper(&self, player: i32) -> Option<Sleeper>;

    fn lie_spot(&self, block: [i32; 3]) -> Option<[i32; 3]>;

    fn cat_relaxing_near(&self, spot: [i32; 3]) -> bool;

    fn set_relax_state_one(&mut self, relaxed: bool);

    fn wakes_with_gift(&mut self) -> bool;

    fn give_morning_gift(&mut self);
}

fn block_of(position: [f64; 3]) -> [i32; 3] {
    position.map(|value| value.floor() as i32)
}

fn spot_center([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x), f64::from(y), f64::from(z)]
}

#[derive(Default)]
pub struct CatRelaxOnOwnerGoal {
    owner: Option<i32>,
    spot: Option<[i32; 3]>,
    on_bed_ticks: i32,
}

impl CatRelaxOnOwnerGoal {
    fn sleeper<C: RelaxerView>(&self, mob: &C) -> Option<Sleeper> {
        self.owner.and_then(|id| mob.sleeper(id))
    }
}

impl<C: RelaxerView> Goal<C> for CatRelaxOnOwnerGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if !mob.tame() || mob.ordered_to_sit() {
            return false;
        }
        let Some(owner) = mob.owner_player() else {
            return false;
        };
        self.owner = Some(owner.glimpse.id);
        if !owner.sleeping || mob.distance_to_sqr(owner.glimpse.position) > RELAX_RANGE_SQR {
            return false;
        }
        let Some(spot) = mob.lie_spot(block_of(owner.glimpse.position)) else {
            return false;
        };
        self.spot = Some(spot);
        !mob.cat_relaxing_near(spot)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        let sleeping = self.sleeper(mob).is_some_and(|owner| owner.sleeping);
        mob.tame()
            && !mob.ordered_to_sit()
            && sleeping
            && self.spot.is_some_and(|spot| !mob.cat_relaxing_near(spot))
    }

    fn start(&mut self, mob: &mut C) {
        if let Some(spot) = self.spot {
            mob.set_in_sitting_pose(false);
            mob.move_to(spot_center(spot), RELAX_SPEED);
        }
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_lying(false);
        let sleep_timer = self.sleeper(mob).map_or(0, |owner| owner.sleep_timer);
        if sleep_timer >= GIFT_SLEEP && mob.wakes_with_gift() {
            mob.give_morning_gift();
        }
        self.on_bed_ticks = 0;
        mob.set_relax_state_one(false);
        mob.stop_navigation();
    }

    fn tick(&mut self, mob: &mut C) {
        let (Some(owner), Some(spot)) = (self.sleeper(mob), self.spot) else {
            return;
        };
        mob.set_in_sitting_pose(false);
        mob.move_to(spot_center(spot), RELAX_SPEED);
        if mob.distance_to_sqr(owner.glimpse.position) >= ON_BED_SQR {
            mob.set_lying(false);
            return;
        }
        self.on_bed_ticks += 1;
        if self.on_bed_ticks > reduced_tick_delay(ON_BED_TICKS) {
            mob.set_lying(true);
            mob.set_relax_state_one(false);
            return;
        }
        let (body, _) = mob.parts();
        let [y_rot, x_rot] = look_at_rotation(
            body.position(),
            body.eye_y(),
            &owner.glimpse,
            [body.y_rot(), body.x_rot()],
            RELAX_LOOK,
        );
        body.set_x_rot(x_rot);
        body.set_y_rot(y_rot);
        mob.set_relax_state_one(true);
    }
}
