use super::tamable::TamableView;
use crate::controls::Controlled;
use crate::flags::Flags;
use crate::mob::{Glimpse, body_box, boxes_intersect};
use crate::selector::Goal;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub glimpse: Glimpse,
    pub spectator: bool,
    pub flying: bool,
    pub in_water: bool,
    pub in_powder_snow: bool,
}

pub trait ShoulderRiderView: TamableView {
    fn owner_seat(&self) -> Option<Seat>;

    fn can_sit_on_shoulder(&self) -> bool;

    fn in_sitting_pose(&self) -> bool;

    fn sit_on_shoulder(&mut self, owner: i32) -> bool;
}

#[derive(Default)]
pub struct LandOnOwnersShoulderGoal {
    sitting_on_shoulder: bool,
}

impl<C: ShoulderRiderView> Goal<C> for LandOnOwnersShoulderGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let Some(owner) = mob.owner_seat() else {
            return false;
        };
        let can_be_sat_on =
            !owner.spectator && !owner.flying && !owner.in_water && !owner.in_powder_snow;
        !mob.ordered_to_sit() && can_be_sat_on && mob.can_sit_on_shoulder()
    }

    fn is_interruptable(&self) -> bool {
        !self.sitting_on_shoulder
    }

    fn start(&mut self, _mob: &mut C) {
        self.sitting_on_shoulder = false;
    }

    fn tick(&mut self, mob: &mut C) {
        if self.sitting_on_shoulder || mob.in_sitting_pose() || mob.leashed() {
            return;
        }
        let Some(owner) = mob.owner_seat() else {
            return;
        };
        let body = mob.body();
        let own = body_box(body.position(), [body.width(), body.height()]);
        if boxes_intersect(own, body_box(owner.glimpse.position, owner.glimpse.size)) {
            self.sitting_on_shoulder = mob.sit_on_shoulder(owner.glimpse.id);
        }
    }
}
