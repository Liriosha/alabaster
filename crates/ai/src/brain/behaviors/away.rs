use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::keys::WALK_TARGET;
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, Memory, MemoryStatus, PositionTracker, WalkTarget};
use crate::brain::view::{BrainMob, tracker_position};
use crate::goals::land_pos_away;

const FLEE_ATTEMPTS: usize = 10;
const FLEE_HORIZONTAL: f64 = 16.0;
const FLEE_VERTICAL: i32 = 7;

#[derive(Clone, Copy)]
enum Source {
    Entity(Memory<EntityRef>),
    Block(Memory<[i32; 3]>),
}

pub struct SetWalkTargetAwayFrom {
    source: Source,
    speed: f32,
    distance: f64,
    interrupt: bool,
    conditions: [(MemoryKind, MemoryStatus); 2],
}

impl SetWalkTargetAwayFrom {
    pub fn entity(
        memory: Memory<EntityRef>,
        speed: f32,
        distance: i32,
        interrupt: bool,
    ) -> SetWalkTargetAwayFrom {
        SetWalkTargetAwayFrom::of(
            Source::Entity(memory),
            memory.kind,
            speed,
            distance,
            interrupt,
        )
    }

    pub fn pos(
        memory: Memory<[i32; 3]>,
        speed: f32,
        distance: i32,
        interrupt: bool,
    ) -> SetWalkTargetAwayFrom {
        SetWalkTargetAwayFrom::of(
            Source::Block(memory),
            memory.kind,
            speed,
            distance,
            interrupt,
        )
    }

    fn of(
        source: Source,
        kind: MemoryKind,
        speed: f32,
        distance: i32,
        interrupt: bool,
    ) -> SetWalkTargetAwayFrom {
        SetWalkTargetAwayFrom {
            source,
            speed,
            distance: f64::from(distance),
            interrupt,
            conditions: [
                (MemoryKind::WalkTarget, MemoryStatus::Registered),
                (kind, MemoryStatus::ValuePresent),
            ],
        }
    }

    fn avoided<C: BrainMob>(&self, mob: &C) -> Option<[f64; 3]> {
        match self.source {
            Source::Entity(memory) => mob
                .memories()
                .get_copy(memory)
                .and_then(|EntityRef(id)| mob.living(id))
                .map(|living| living.glimpse.position),
            Source::Block(memory) => mob
                .memories()
                .get_copy(memory)
                .map(|[x, y, z]| [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]),
        }
    }
}

impl<C: BrainMob> Trigger<C> for SetWalkTargetAwayFrom {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let target = mob.memories().get_copy(WALK_TARGET);
        if target.is_some() && !self.interrupt {
            return false;
        }
        let body = mob.position();
        let Some(avoid) = self.avoided(mob) else {
            return false;
        };
        let to_avoid = [avoid[0] - body[0], avoid[1] - body[1], avoid[2] - body[2]];
        if to_avoid.iter().map(|axis| axis * axis).sum::<f64>() >= self.distance * self.distance {
            return false;
        }
        if let Some(walk) = target.filter(|walk| walk.speed == self.speed)
            && let Some(current) = tracker_position(mob, walk.target)
        {
            let direction = [
                current[0] - body[0],
                current[1] - body[1],
                current[2] - body[2],
            ];
            if direction
                .iter()
                .zip(to_avoid)
                .map(|(a, b)| a * b)
                .sum::<f64>()
                < 0.0
            {
                return false;
            }
        }
        for _ in 0..FLEE_ATTEMPTS {
            if let Some(flee) = land_pos_away(mob, [0.0, FLEE_HORIZONTAL], FLEE_VERTICAL, avoid) {
                mob.memories_mut().set(
                    WALK_TARGET,
                    WalkTarget {
                        target: PositionTracker::Block(flee.map(|axis| axis.floor() as i32)),
                        speed: self.speed,
                        close_enough: 0,
                    },
                );
                break;
            }
        }
        true
    }
}
