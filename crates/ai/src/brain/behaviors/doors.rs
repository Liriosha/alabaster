use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::keys::{DOORS_TO_CLOSE, NEAREST_LIVING_ENTITIES};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{GlobalPos, MemoryStatus, Positions};
use crate::brain::view::BrainBody;

const RECHECK_COOLDOWN: i32 = 20;
const CLOSE_DISTANCE: f64 = 3.0;
const HOLD_OPEN_DISTANCE: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathStep {
    pub previous: Option<[i32; 3]>,
    pub next: Option<[i32; 3]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DoorUser {
    pub kind: u32,
    pub position: [f64; 3],
}

pub trait DoorUserView: BrainBody {
    fn door_user(&self) -> DoorUser;

    fn nearby_door_user(&self, id: i32) -> Option<DoorUser>;

    fn path_step(&self) -> Option<PathStep>;

    fn path_step_of(&self, id: i32) -> Option<PathStep>;

    fn mob_door_open(&self, pos: [i32; 3]) -> Option<bool>;

    fn set_mob_door_open(&mut self, pos: [i32; 3], open: bool);
}

fn closer_to_center(pos: [i32; 3], point: [f64; 3], distance: f64) -> bool {
    let sqr: f64 = (0..3)
        .map(|axis| (f64::from(pos[axis]) + 0.5 - point[axis]).powi(2))
        .sum();
    sqr < distance * distance
}

fn mob_coming_through<C: DoorUserView>(mob: &C, other: i32, door: [i32; 3]) -> bool {
    let Some(step) = mob.path_step_of(other) else {
        return false;
    };
    let (Some(previous), Some(next)) = (step.previous, step.next) else {
        return false;
    };
    door == previous || door == next
}

fn others_coming_through<C: DoorUserView>(
    mob: &C,
    door: [i32; 3],
    nearest: Option<&[i32]>,
) -> bool {
    let Some(nearest) = nearest else {
        return false;
    };
    let kind = mob.door_user().kind;
    nearest.iter().any(|&other| {
        mob.nearby_door_user(other).is_some_and(|user| {
            user.kind == kind
                && closer_to_center(door, user.position, HOLD_OPEN_DISTANCE)
                && mob_coming_through(mob, other, door)
        })
    })
}

fn close_if_unused<C: DoorUserView>(mob: &mut C, at: &GlobalPos, nearest: Option<&[i32]>) {
    if at.dimension != mob.dimension()
        || !closer_to_center(at.pos, mob.door_user().position, CLOSE_DISTANCE)
    {
        return;
    }
    if mob.mob_door_open(at.pos) != Some(true) || others_coming_through(mob, at.pos, nearest) {
        return;
    }
    mob.set_mob_door_open(at.pos, false);
}

pub fn close_doors_passed_through<C: DoorUserView>(
    mob: &mut C,
    from: Option<[i32; 3]>,
    to: Option<[i32; 3]>,
) {
    let Some(doors) = mob
        .memories()
        .get(DOORS_TO_CLOSE)
        .map(|doors| doors.0.clone())
    else {
        return;
    };
    let nearest = mob
        .memories()
        .get(NEAREST_LIVING_ENTITIES)
        .map(|nearest| nearest.0.clone());
    let mut kept = Vec::new();
    for at in doors {
        if from == Some(at.pos) || to == Some(at.pos) {
            kept.push(at);
        } else {
            close_if_unused(mob, &at, nearest.as_deref());
        }
    }
    if let Some(held) = mob.memories_mut().get_mut(DOORS_TO_CLOSE) {
        held.0 = kept;
    }
}

fn remember_door_to_close<C: DoorUserView>(mob: &mut C, pos: [i32; 3]) {
    let at = GlobalPos {
        dimension: mob.dimension(),
        pos,
    };
    match mob.memories_mut().get_mut(DOORS_TO_CLOSE) {
        Some(doors) if !doors.0.contains(&at) => doors.0.push(at),
        Some(_) => {}
        None => mob.memories_mut().set(DOORS_TO_CLOSE, Positions(vec![at])),
    }
}

#[derive(Default)]
pub struct InteractWithDoor {
    last_checked: Option<[i32; 3]>,
    remaining_cooldown: i32,
}

const DOOR_CONDITIONS: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::Path, MemoryStatus::ValuePresent),
    (MemoryKind::DoorsToClose, MemoryStatus::Registered),
    (MemoryKind::Mobs, MemoryStatus::Registered),
];

impl InteractWithDoor {
    fn open_on_path<C: DoorUserView>(mob: &mut C, pos: [i32; 3], remember_open: bool) {
        let Some(open) = mob.mob_door_open(pos) else {
            return;
        };
        if !open {
            mob.set_mob_door_open(pos, true);
        }
        if remember_open || !open {
            remember_door_to_close(mob, pos);
        }
    }
}

impl<C: DoorUserView> Trigger<C> for InteractWithDoor {
    fn conditions(&self) -> &Conditions {
        &DOOR_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let Some(PathStep {
            previous: Some(from),
            next: Some(to),
        }) = mob.path_step()
        else {
            return false;
        };
        if self.last_checked == Some(to) {
            self.remaining_cooldown = RECHECK_COOLDOWN;
        } else {
            self.remaining_cooldown -= 1;
            if self.remaining_cooldown > 0 {
                return false;
            }
        }
        self.last_checked = Some(to);
        InteractWithDoor::open_on_path(mob, from, true);
        InteractWithDoor::open_on_path(mob, to, false);
        close_doors_passed_through(mob, Some(from), Some(to));
        true
    }
}
