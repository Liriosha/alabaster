mod flight;
mod graph;
mod history;
mod life;
mod phases;
mod sight;
mod sitting;
mod soaring;
mod walls;

use calcite_ai::{PlayerGlimpse, Sensing};
use calcite_data::entity_data_ids::ENDER_DRAGON_DATA_PHASE;
use calcite_nbt::{Compound, Tag};
use calcite_pathfinding::NodeGraph;
use calcite_protocol::play::EntityValue;
use calcite_random::LegacyRandom;

use super::hostile::Hostile;
use super::hurt::Place;
use super::living::Living;
use super::voice::{Voice, sound_id};
use super::{MobKind, MobState};
use crate::game::entities::Entities;
use crate::game::entities::Title;
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::{Behavior, Entity};
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;
use crate::game::play::body::Body;
use crate::physics::{Aabb, Dimensions};
use crate::world::Level;
use crate::world::dragon_fight::DragonFight;
use crate::world::loot_world::ScoreMirror;
use history::FlightHistory;
use phases::Phases;

pub use flight::ai_step;
pub use life::{Ending, hurt, hurt_part, kill, killing_blow, refuses_knockback, tick_death};
pub use phases::Phase;

pub const ENDER_DRAGON: &str = "minecraft:ender_dragon";
pub const PART_COUNT: usize = 8;
pub const SOUND_VOLUME: f32 = 5.0;
pub const PODIUM: [i32; 3] = [0, 0, 0];
const DRAGON_PHASE: &str = "DragonPhase";
const DEATH_TIME: &str = "DragonDeathTime";
const SITTING_DAMAGE: &str = "sitting_damage_received";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Head,
    Neck,
    Body,
    Tail1,
    Tail2,
    Tail3,
    Wing1,
    Wing2,
}

const PART_EYE_SCALE: f32 = 0.85;

pub const PARTS: [Part; PART_COUNT] = [
    Part::Head,
    Part::Neck,
    Part::Body,
    Part::Tail1,
    Part::Tail2,
    Part::Tail3,
    Part::Wing1,
    Part::Wing2,
];

impl Part {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn size(self) -> [f32; 2] {
        match self {
            Part::Head => [1.0, 1.0],
            Part::Neck => [3.0, 3.0],
            Part::Body => [5.0, 3.0],
            Part::Tail1 | Part::Tail2 | Part::Tail3 => [2.0, 2.0],
            Part::Wing1 | Part::Wing2 => [4.0, 2.0],
        }
    }

    pub fn dimensions(self) -> Dimensions {
        let [width, height] = self.size();
        Dimensions {
            width,
            height,
            eye_height: height * PART_EYE_SCALE,
        }
    }

    fn full_damage(self) -> bool {
        matches!(self, Part::Head | Part::Neck)
    }
}

pub struct Sighting {
    pub uuid: u128,
    pub progress: f32,
    pub title: Option<Title>,
}

pub enum DragonAct {
    Wing {
        area: Aabb,
        center: [f64; 2],
        sitting: bool,
    },
    Bite(Aabb),
    Flame([f64; 3]),
    Quench(i32),
    Ignite(i32, i32),
    Seen(Box<Sighting>),
    Killed(u128),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FightView {
    pub dragon: Option<u128>,
    pub crystals: i32,
    pub previously_killed: bool,
}

impl FightView {
    pub fn of(fight: &DragonFight) -> FightView {
        FightView {
            dragon: fight.dragon_uuid,
            crystals: fight.alive_crystals,
            previously_killed: fight.previously_killed,
        }
    }
}

pub struct Arena<'a> {
    pub level: &'a Level,
    pub store: &'a Entities,
    pub players: &'a [PlayerGlimpse],
    pub teams: &'a ScoreMirror,
    pub griefing: bool,
    pub fight: Option<FightView>,
}

#[derive(Default)]
pub struct Dragon {
    phases: Phases,
    history: FlightHistory,
    parts: [[f64; 3]; PART_COUNT],
    flap_time: f32,
    o_flap_time: f32,
    in_wall: bool,
    death_time: i32,
    y_rot_a: f32,
    nearest_crystal: Option<i32>,
    fight: bool,
    sitting_damage: f32,
    graph: Option<NodeGraph>,
}

impl Dragon {
    pub fn voice(&self, voice: Voice) -> Option<u32> {
        let name = match voice {
            Voice::Ambient => "minecraft:entity.ender_dragon.ambient",
            Voice::Hurt => "minecraft:entity.ender_dragon.hurt",
            Voice::Death => "minecraft:entity.generic.death",
            Voice::Step | Voice::Eat => return None,
        };
        Some(sound_id(name))
    }

    pub fn save(&self, put: &mut impl FnMut(&str, Tag)) {
        put(DRAGON_PHASE, Tag::Int(self.phases.current().id()));
        put(DEATH_TIME, Tag::Int(self.death_time));
        put(SITTING_DAMAGE, Tag::Float(self.sitting_damage));
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData) {
        if let Some(id) = tag.int(DRAGON_PHASE) {
            let mut ended = Vec::new();
            self.phases.set(Phase::by_id(id), data, &mut ended);
        }
        self.death_time = tag.int(DEATH_TIME).unwrap_or(0);
        self.sitting_damage = tag.float(SITTING_DAMAGE).unwrap_or(0.0);
    }

    pub fn phase(&self) -> Phase {
        self.phases.current()
    }

    pub fn part_box(&self, part: Part) -> Aabb {
        let [width, height] = part.size();
        Aabb::of_body(self.parts[part.index()], width, height)
    }

    pub fn part_position(&self, part: Part) -> [f64; 3] {
        self.parts[part.index()]
    }

    pub fn move_part(&mut self, part: Part, position: [f64; 3]) {
        self.parts[part.index()] = position;
    }

    pub fn adopt_flame(&mut self, cloud: i32) {
        self.phases.adopt_flame(cloud);
    }
}

pub struct Me<'a> {
    pub uuid: u128,
    pub tick_count: i32,
    pub eye_height: f64,
    pub body: &'a mut Body,
    pub random: &'a mut LegacyRandom,
    pub data: &'a mut SynchedData,
    pub living: &'a mut Living,
    pub sensing: &'a mut Sensing,
    pub dragon: &'a mut Dragon,
}

impl Me<'_> {
    pub fn of(entity: &mut Entity) -> Option<Me<'_>> {
        let eye_height = f64::from(entity.size().eye_height);
        let Entity {
            uuid,
            tick_count,
            body,
            random,
            data,
            behavior,
            ..
        } = entity;
        let Behavior::Mob(mob) = behavior else {
            return None;
        };
        let MobState {
            living,
            sensing,
            kind,
            ..
        } = &mut **mob;
        let MobKind::Hostile(Hostile::Dragon(dragon)) = kind else {
            return None;
        };
        Some(Me {
            uuid: *uuid,
            tick_count: *tick_count,
            eye_height,
            body,
            random,
            data,
            living,
            sensing,
            dragon,
        })
    }

    pub fn position(&self) -> [f64; 3] {
        self.body.position
    }

    pub fn y_rot(&self) -> f32 {
        self.body.rotation[0]
    }

    pub fn eye(&self) -> [f64; 3] {
        let [x, y, z] = self.body.position;
        [x, y + self.eye_height, z]
    }

    pub fn part(&self, part: Part) -> [f64; 3] {
        self.dragon.parts[part.index()]
    }

    pub fn distance_sqr(&self, [x, y, z]: [f64; 3]) -> f64 {
        let [mx, my, mz] = self.body.position;
        let (dx, dy, dz) = (x - mx, y - my, z - mz);
        dx * dx + dy * dy + dz * dz
    }

    pub fn set_phase(&mut self, phase: Phase, effects: &mut Vec<Effect>) {
        self.dragon.phases.set(phase, self.data, effects);
    }
}

pub fn set_phase_data(data: &mut SynchedData, phase: Phase) {
    data.set(ENDER_DRAGON_DATA_PHASE, EntityValue::Int(phase.id()));
}

pub fn dragon_of(entity: &Entity) -> Option<&Dragon> {
    match &super::state(entity)?.kind {
        MobKind::Hostile(Hostile::Dragon(dragon)) => Some(dragon),
        _ => None,
    }
}

pub fn dragon_of_mut(entity: &mut Entity) -> Option<&mut Dragon> {
    match &mut entity.behavior {
        Behavior::Mob(mob) => match &mut mob.kind {
            MobKind::Hostile(Hostile::Dragon(dragon)) => Some(dragon),
            _ => None,
        },
        _ => None,
    }
}

pub fn begin_fight(entity: &mut Entity) {
    let Entity { data, behavior, .. } = entity;
    let Behavior::Mob(mob) = behavior else {
        return;
    };
    let MobKind::Hostile(Hostile::Dragon(dragon)) = &mut mob.kind else {
        return;
    };
    dragon.fight = true;
    dragon
        .phases
        .set(Phase::HoldingPattern, data, &mut Vec::new());
}

pub fn crystal_destroyed(
    entity: &mut Entity,
    (crystal, damage): (i32, f32),
    source: &DamageSource,
    player: Option<PlayerGlimpse>,
    (arena, place): (&Arena, &Place),
    effects: &mut Vec<Effect>,
) {
    let Some(dragon) = dragon_of(entity) else {
        return;
    };
    let attached = dragon.fight;
    if dragon.nearest_crystal == Some(crystal) {
        life::hurt_head(entity, source, damage, place, effects);
    }
    let arena = &Arena {
        fight: arena.fight.filter(|_| attached),
        ..*arena
    };
    if let Some(mut me) = Me::of(entity) {
        sitting::on_crystal_destroyed(&mut me, arena, player, effects);
    }
}

pub fn is_dragon(entity: &Entity) -> bool {
    dragon_of(entity).is_some()
}

pub fn part_count(kind: usize) -> usize {
    if calcite_data::entity_types()[kind].name == ENDER_DRAGON {
        PART_COUNT
    } else {
        0
    }
}

pub fn part_of(id: i32, dragon: i32) -> Option<Part> {
    PARTS.get(usize::try_from(id - dragon - 1).ok()?).copied()
}
