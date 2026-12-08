use calcite_ai::{
    AvoidEntityGoal, FishSwimGoal, FollowFlockLeaderGoal, MoveStyle, PanicGoal, PufferfishPuffGoal,
    Threats,
};
use calcite_data::entity_data_ids::ABSTRACT_FISH_FROM_BUCKET;
use calcite_nbt::{Compound, Tag};
use calcite_pathfinding::{NavigationKind, PathType};
use calcite_protocol::play::EntityValue;
use calcite_random::{LegacyRandom, RandomSource};

use super::super::navigation::Navigation;
use super::super::voice::{Voice, sound_effect, sound_id};
use super::super::{MobKind, MobState, mob_mut};
use super::Aquatic;
use super::tadpole::{self, TADPOLE, Tadpole};
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::body::{Body, Physique, Place};
use crate::physics::Dimensions;

pub const COD: &str = "minecraft:cod";
pub const SALMON: &str = "minecraft:salmon";
pub const PUFFERFISH: &str = "minecraft:pufferfish";
pub const TROPICAL_FISH: &str = "minecraft:tropical_fish";
pub const SOUND_VOLUME: f32 = 1.0;
const FROM_BUCKET: &str = "FromBucket";
const PANIC_SPEED: f64 = 1.25;
const AVOID_DISTANCE: f32 = 8.0;
const AVOID_WALK_SPEED: f64 = 1.6;
const AVOID_SPRINT_SPEED: f64 = 1.4;
const MAX_SCHOOL_SIZE: i32 = 8;
const SALMON_SCHOOL_SIZE: i32 = 5;
const SWIM_SOUND: &str = "minecraft:entity.fish.swim";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FishKind {
    Cod,
    Salmon,
    Pufferfish,
    TropicalFish,
    Tadpole(Tadpole),
}

struct Species {
    class: &'static str,
    bucket: &'static str,
    pickup: &'static str,
    ambient: Option<&'static str>,
    hurt: &'static str,
    death: &'static str,
    flop: &'static str,
}

const COD_SPECIES: Species = Species {
    class: "Cod",
    bucket: "minecraft:cod_bucket",
    pickup: FISH_PICKUP,
    ambient: Some("minecraft:entity.cod.ambient"),
    hurt: "minecraft:entity.cod.hurt",
    death: "minecraft:entity.cod.death",
    flop: "minecraft:entity.cod.flop",
};
const SALMON_SPECIES: Species = Species {
    class: "Salmon",
    bucket: "minecraft:salmon_bucket",
    pickup: FISH_PICKUP,
    ambient: Some("minecraft:entity.salmon.ambient"),
    hurt: "minecraft:entity.salmon.hurt",
    death: "minecraft:entity.salmon.death",
    flop: "minecraft:entity.salmon.flop",
};
const PUFFERFISH_SPECIES: Species = Species {
    class: "Pufferfish",
    bucket: "minecraft:pufferfish_bucket",
    pickup: FISH_PICKUP,
    ambient: None,
    hurt: "minecraft:entity.puffer_fish.hurt",
    death: "minecraft:entity.puffer_fish.death",
    flop: "minecraft:entity.puffer_fish.flop",
};
const TROPICAL_SPECIES: Species = Species {
    class: "TropicalFish",
    bucket: "minecraft:tropical_fish_bucket",
    pickup: FISH_PICKUP,
    ambient: Some("minecraft:entity.tropical_fish.ambient"),
    hurt: "minecraft:entity.tropical_fish.hurt",
    death: "minecraft:entity.tropical_fish.death",
    flop: "minecraft:entity.tropical_fish.flop",
};

const TADPOLE_SPECIES: Species = Species {
    class: "Tadpole",
    bucket: "minecraft:tadpole_bucket",
    pickup: "minecraft:item.bucket.fill_tadpole",
    ambient: None,
    hurt: "minecraft:entity.tadpole.hurt",
    death: "minecraft:entity.tadpole.death",
    flop: "minecraft:entity.tadpole.flop",
};
const FISH_PICKUP: &str = "minecraft:item.bucket.fill_fish";

pub struct Fish {
    pub kind: FishKind,
    pub leader: Option<i32>,
    pub school_size: i32,
    pub puffing: super::pufferfish::Puffing,
    pub school: bool,
}

pub fn set_from_bucket(data: &mut SynchedData, from_bucket: bool) {
    data.set(ABSTRACT_FISH_FROM_BUCKET, EntityValue::Bool(from_bucket));
}

pub fn swim_sound() -> u32 {
    sound_id(SWIM_SOUND)
}

impl Fish {
    pub fn create(name: &str) -> Option<Fish> {
        let kind = match name {
            COD => FishKind::Cod,
            SALMON => FishKind::Salmon,
            PUFFERFISH => FishKind::Pufferfish,
            TROPICAL_FISH => FishKind::TropicalFish,
            TADPOLE => FishKind::Tadpole(Tadpole::default()),
            _ => return None,
        };
        Some(Fish {
            kind,
            leader: None,
            school_size: 1,
            puffing: super::pufferfish::Puffing::default(),
            school: true,
        })
    }

    fn species(&self) -> &'static Species {
        match self.kind {
            FishKind::Cod => &COD_SPECIES,
            FishKind::Salmon => &SALMON_SPECIES,
            FishKind::Pufferfish => &PUFFERFISH_SPECIES,
            FishKind::TropicalFish => &TROPICAL_SPECIES,
            FishKind::Tadpole(_) => &TADPOLE_SPECIES,
        }
    }

    pub fn schooling(&self) -> bool {
        matches!(
            self.kind,
            FishKind::Cod | FishKind::Salmon | FishKind::TropicalFish
        )
    }

    pub fn counts_as_from_bucket(&self, data: &SynchedData) -> bool {
        match self.kind {
            FishKind::Tadpole(_) => true,
            FishKind::Cod | FishKind::Salmon | FishKind::Pufferfish | FishKind::TropicalFish => {
                data.boolean(ABSTRACT_FISH_FROM_BUCKET)
            }
        }
    }

    pub fn tadpole(&self) -> bool {
        matches!(self.kind, FishKind::Tadpole(_))
    }

    pub fn pickup_sound(&self) -> &'static str {
        self.species().pickup
    }

    pub fn bucket_tags(&self, data: &SynchedData, tag: &mut Compound) {
        if let FishKind::Tadpole(tadpole) = &self.kind {
            tadpole.bucket_tags(data, tag);
        }
    }

    pub fn max_school_size(&self) -> i32 {
        match self.kind {
            FishKind::Salmon => SALMON_SCHOOL_SIZE,
            FishKind::Cod
            | FishKind::Pufferfish
            | FishKind::TropicalFish
            | FishKind::Tadpole(_) => MAX_SCHOOL_SIZE,
        }
    }

    pub fn class_name(&self) -> &'static str {
        self.species().class
    }

    pub fn bucket(&self) -> &'static str {
        self.species().bucket
    }

    pub fn voice(&self, voice: Voice) -> Option<u32> {
        let species = self.species();
        let name = match voice {
            Voice::Ambient => species.ambient?,
            Voice::Hurt => species.hurt,
            Voice::Death => species.death,
            Voice::Eat | Voice::Step => return None,
        };
        Some(sound_id(name))
    }

    pub fn flop_sound(&self) -> u32 {
        sound_id(self.species().flop)
    }

    pub fn dimensions(&self, adult: Dimensions, data: &SynchedData) -> Dimensions {
        let scale = match self.kind {
            FishKind::Salmon => super::fish_variants::salmon_scale(data),
            FishKind::Pufferfish => super::pufferfish::scale(data),
            FishKind::Cod | FishKind::TropicalFish | FishKind::Tadpole(_) => return adult,
        };
        Dimensions {
            width: adult.width * scale,
            height: adult.height * scale,
            eye_height: adult.eye_height * scale,
        }
    }

    pub fn save(&self, data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
        put(
            FROM_BUCKET,
            Tag::Byte(i8::from(self.counts_as_from_bucket(data))),
        );
        match &self.kind {
            FishKind::Salmon => super::fish_variants::save_salmon(data, put),
            FishKind::Pufferfish => super::pufferfish::save(data, put),
            FishKind::TropicalFish => super::fish_variants::save_tropical(data, put),
            FishKind::Tadpole(tadpole) => tadpole.save(data, put),
            FishKind::Cod => {}
        }
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData) {
        if let FishKind::Tadpole(tadpole) = &mut self.kind {
            tadpole.load(tag, data);
            return;
        }
        set_from_bucket(data, tag.boolean(FROM_BUCKET).unwrap_or(false));
        match self.kind {
            FishKind::Salmon => super::fish_variants::load_salmon(tag, data),
            FishKind::Pufferfish => super::pufferfish::load(tag, data),
            FishKind::TropicalFish => super::fish_variants::load_tropical(tag, data),
            FishKind::Cod | FishKind::Tadpole(_) => {}
        }
    }

    pub fn register_goals(
        kind: FishKind,
        schooling: bool,
        mob: &mut MobState,
        random: &mut LegacyRandom,
    ) {
        Fish::register_fish_goals((schooling, kind == FishKind::Pufferfish), mob, random);
        if let FishKind::Tadpole(_) = kind {
            tadpole::constructed(mob);
        }
    }

    fn register_fish_goals(
        (schooling, puffs): (bool, bool),
        mob: &mut MobState,
        random: &mut LegacyRandom,
    ) {
        mob.navigation = Navigation::of(
            NavigationKind::WaterBound {
                allow_breaching: false,
            },
            &mob.living,
        );
        mob.navigation.malus.set(PathType::Water, 0.0);
        mob.controls.movement.style = MoveStyle::Fish;
        let goals = &mut mob.selectors.goals;
        goals.add_goal(0, Box::new(PanicGoal::new(PANIC_SPEED)));
        goals.add_goal(
            2,
            Box::new(AvoidEntityGoal::new(
                Threats::Players,
                AVOID_DISTANCE,
                AVOID_WALK_SPEED,
                AVOID_SPRINT_SPEED,
            )),
        );
        goals.add_goal(4, Box::new(FishSwimGoal::default()));
        if puffs {
            goals.add_goal(1, Box::new(PufferfishPuffGoal));
        }
        if schooling {
            goals.add_goal(5, Box::new(FollowFlockLeaderGoal::new(random)));
        }
    }
}

const FLOP_SPREAD: f32 = 0.05;
const FLOP_LIFT: f64 = 0.4f32 as f64;
const WATER_PUSH: f32 = 0.01;
const WATER_SPEED_KEPT: f64 = 0.9;
const IDLE_SINK: f64 = 0.005;

pub fn flop(entity: &mut Entity, effects: &mut Vec<Effect>) {
    let Some(MobKind::Aquatic(Aquatic::Fish(fish))) =
        super::super::state(entity).map(|mob| &mob.kind)
    else {
        return;
    };
    let [vertical, _] = entity.body.collisions();
    if entity.in_water() || !entity.body.on_ground || !vertical {
        return;
    }
    let sound = fish.flop_sound();
    let random = &mut entity.random;
    let dx = (random.next_float() * 2.0 - 1.0) * FLOP_SPREAD;
    let dz = (random.next_float() * 2.0 - 1.0) * FLOP_SPREAD;
    let body = &mut entity.body;
    body.delta = [
        body.delta[0] + f64::from(dx),
        body.delta[1] + FLOP_LIFT,
        body.delta[2] + f64::from(dz),
    ];
    body.on_ground = false;
    body.needs_sync = true;
    let position = entity.body.position;
    let Entity {
        data,
        random,
        behavior,
        ..
    } = entity;
    let voicing = mob_mut(behavior).voicing();
    effects.extend(sound_effect(data, random, position, sound, &voicing));
}

pub fn travel_in_water(
    body: &mut Body,
    place: &Place,
    physique: &Physique,
    input: [f32; 3],
    targeting: bool,
) {
    body.move_relative(WATER_PUSH, input);
    let delta = body.delta;
    body.move_by(place, physique, delta);
    body.delta = body.delta.map(|axis| axis * WATER_SPEED_KEPT);
    if !targeting {
        body.delta[1] -= IDLE_SINK;
    }
}
