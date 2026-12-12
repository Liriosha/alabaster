use crate::controls::Controlled;
use crate::flags::Flags;
use crate::goals::raid::RaiderView;
use crate::mob::MobView;
use crate::selector::Goal;

const DOOR_REACH_SQUARED: f64 = 2.25;
const FORGET_TICKS: i32 = 20;

pub trait DoorView: MobView {
    fn horizontal_collision(&self) -> bool;

    fn path_nodes_ahead(&self) -> Option<Vec<[i32; 3]>>;

    fn is_wooden_door(&self, block: [i32; 3]) -> bool;

    fn door_open(&self, block: [i32; 3]) -> Option<bool>;
}

pub trait DoorOpenerView: DoorView {
    fn set_door_open(&mut self, block: [i32; 3], open: bool);
}

pub(crate) struct DoorInteract {
    pub(crate) door: [i32; 3],
    has_door: bool,
}

impl DoorInteract {
    pub(crate) fn new() -> DoorInteract {
        DoorInteract {
            door: [0; 3],
            has_door: false,
        }
    }

    pub(crate) fn is_open<C: DoorView>(&mut self, mob: &C) -> bool {
        if !self.has_door {
            return false;
        }
        match mob.door_open(self.door) {
            Some(open) => open,
            None => {
                self.has_door = false;
                false
            }
        }
    }

    pub(crate) fn find<C: DoorView>(&mut self, mob: &C) -> bool {
        if !mob.ground_navigation() || !mob.horizontal_collision() {
            return false;
        }
        let Some(nodes) = mob.path_nodes_ahead() else {
            return false;
        };
        let [mx, _, mz] = mob.body().position();
        for [x, y, z] in nodes {
            self.door = [x, y + 1, z];
            let (dx, dz) = (mx - f64::from(x), mz - f64::from(z));
            if dx * dx + dz * dz <= DOOR_REACH_SQUARED {
                self.has_door = mob.is_wooden_door(self.door);
                if self.has_door {
                    return true;
                }
            }
        }
        let [bx, by, bz] = mob.body().block_position();
        self.door = [bx, by + 1, bz];
        self.has_door = mob.is_wooden_door(self.door);
        self.has_door
    }

    fn set_open<C: DoorOpenerView>(&self, mob: &mut C, open: bool) {
        if self.has_door && mob.door_open(self.door).is_some() {
            mob.set_door_open(self.door, open);
        }
    }
}

pub struct OpenDoorGoal {
    door: DoorInteract,
    close_door: bool,
    forget_time: i32,
}

impl OpenDoorGoal {
    pub fn new(close_door: bool) -> OpenDoorGoal {
        OpenDoorGoal {
            door: DoorInteract::new(),
            close_door,
            forget_time: 0,
        }
    }
}

impl<C: DoorOpenerView> Goal<C> for OpenDoorGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.door.find(mob)
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        self.close_door && self.forget_time > 0
    }

    fn start(&mut self, mob: &mut C) {
        self.forget_time = FORGET_TICKS;
        self.door.set_open(mob, true);
    }

    fn stop(&mut self, mob: &mut C) {
        self.door.set_open(mob, false);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, _mob: &mut C) {
        self.forget_time -= 1;
    }
}

pub struct RaiderOpenDoorGoal {
    open: OpenDoorGoal,
}

impl Default for RaiderOpenDoorGoal {
    fn default() -> RaiderOpenDoorGoal {
        RaiderOpenDoorGoal {
            open: OpenDoorGoal::new(false),
        }
    }
}

impl<C: DoorOpenerView + RaiderView> Goal<C> for RaiderOpenDoorGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_use(&mut self.open, mob) && mob.has_active_raid()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.open, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.open, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.open, mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        Goal::<C>::tick(&mut self.open, mob);
    }
}
