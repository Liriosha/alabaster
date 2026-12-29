use calcite_ai::{
    GhastLookGoal, GhastShootFireballGoal, GhastView, MobView, MoveStyle,
    NearestAttackableTargetGoal, Prey, RandomFloatAroundGoal,
};
use calcite_data::entity_data_ids::GHAST_DATA_IS_CHARGING;
use calcite_data::entity_type_id;
use calcite_nbt::{Compound, Tag};
use calcite_physics::{
    Aabb, CollisionContext, FluidState, blocks_intersected_between, collided_along_vector,
    collision_shape,
};
use calcite_protocol::play::EntityValue;
use calcite_world::HeightmapKind;

use super::super::MobState;
use super::super::view::MobCtx;
use super::super::voice::{Voice, sound_id};
use super::NetherCtx;
use super::fireball::{Fireball, LARGE_FIREBALL};
use crate::game::entities::data::SILENT;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;
use crate::game::play::body::{Physique, Place};
use crate::game::spawning::SpawnView;
use crate::physics::LevelView;

pub const GHAST: &str = "minecraft:ghast";
pub const CLASS_NAME: &str = "Ghast";
pub const EXPERIENCE: i32 = 5;
pub const VOLUME: f32 = 5.0;
pub const REFLECTED_DAMAGE: f32 = 1000.0;
pub const MAX_CLUSTER_SIZE: i32 = 1;
const EXPLOSION_POWER: &str = "ExplosionPower";
const DEFAULT_EXPLOSION_POWER: i8 = 1;
const TARGET_INTERVAL: i32 = 10;
const TARGET_HEIGHT: f64 = 4.0;
const FLOAT_PRIORITY: i32 = 5;
const LOOK_PRIORITY: i32 = 7;
const FLYING_SPEED: f32 = 0.02;
const HAPPY_GHAST_AVOIDS: &str = "minecraft:happy_ghast_avoids";

pub struct Ghast {
    pub explosion_power: i8,
}

impl Default for Ghast {
    fn default() -> Ghast {
        Ghast {
            explosion_power: DEFAULT_EXPLOSION_POWER,
        }
    }
}

impl Ghast {
    pub fn save(&self, put: &mut impl FnMut(&str, Tag)) {
        put(EXPLOSION_POWER, Tag::Byte(self.explosion_power));
    }

    pub fn load(&mut self, tag: &Compound) {
        self.explosion_power = tag.byte(EXPLOSION_POWER).unwrap_or(DEFAULT_EXPLOSION_POWER);
    }
}

pub fn constructed(mob: &mut MobState) {
    mob.controls.movement.style = MoveStyle::Ghast {
        float_duration: 0,
        careful: false,
        stopped: false,
    };
    let goals = &mut mob.selectors.goals;
    goals.add_goal(FLOAT_PRIORITY, Box::new(RandomFloatAroundGoal::new(0)));
    goals.add_goal(LOOK_PRIORITY, Box::new(GhastLookGoal));
    goals.add_goal(LOOK_PRIORITY, Box::new(GhastShootFireballGoal::default()));
    let nearest = NearestAttackableTargetGoal::with(Prey::Players, TARGET_INTERVAL, true, None)
        .within_height(TARGET_HEIGHT);
    mob.selectors.targets.add_goal(1, Box::new(nearest));
}

pub fn voice(voice: Voice) -> Option<u32> {
    let name = match voice {
        Voice::Ambient => "minecraft:entity.ghast.ambient",
        Voice::Hurt => "minecraft:entity.ghast.hurt",
        Voice::Death => "minecraft:entity.ghast.death",
        Voice::Eat | Voice::Step => return None,
    };
    Some(sound_id(name))
}

pub fn walk_target_value(_level: &dyn SpawnView, _block: [i32; 3]) -> f32 {
    0.0
}

pub fn reflected_fireball(source: &DamageSource) -> bool {
    let fireball = entity_type_id(LARGE_FIREBALL);
    source
        .direct
        .as_ref()
        .is_some_and(|direct| Some(direct.kind) == fireball)
        && source
            .causing
            .as_ref()
            .is_some_and(|causing| causing.player)
}

pub fn travel(entity: &mut Entity, place: &Place, physique: &Physique, input: [f32; 3]) {
    super::super::flight::travel_flying(entity, place, physique, input, FLYING_SPEED);
}

impl MobCtx<'_> {
    fn ghast(&self) -> Option<&Ghast> {
        match self.nether.as_ref() {
            Some(NetherCtx::Ghast(ghast)) => Some(ghast),
            _ => None,
        }
    }
}

impl GhastView for MobCtx<'_> {
    fn silent(&self) -> bool {
        self.data.boolean(SILENT)
    }

    fn set_charging(&mut self, charging: bool) {
        self.synched
            .push((GHAST_DATA_IS_CHARGING, EntityValue::Bool(charging)));
    }

    fn level_event(&mut self, event: i32) {
        self.effects
            .push(Effect::LevelEvent(event, self.me.body.block_position(), 0));
    }

    fn shoot_large_fireball(&mut self, position: [f64; 3], direction: [f64; 3]) {
        let power = self
            .ghast()
            .map_or(DEFAULT_EXPLOSION_POWER, |ghast| ghast.explosion_power);
        let fireball = Fireball::new(LARGE_FIREBALL, position, direction, self.me.body.rotation);
        let fireball = fireball.map(|fireball| Fireball {
            explosion_power: Some(power),
            ..fireball
        });
        self.effects
            .extend(fireball.map(|fireball| Effect::Fireball(Box::new(fireball))));
    }

    fn motion_blocking_height(&self, x: i32, z: i32) -> i32 {
        self.me.world.levels[self.me.level].height(HeightmapKind::MotionBlocking, x, z)
    }

    fn min_y(&self) -> i32 {
        self.me.world.levels[self.me.level].min_y()
    }

    fn clear_flight(&self, travel: [f64; 3], careful: bool) -> bool {
        let view = LevelView {
            world: self.me.world,
            level: self.me.level,
        };
        let start = self.me.body.position;
        let end = [0, 1, 2].map(|axis| start[axis] + travel[axis]);
        let area = self.me.size.area(start);
        let at_destination = area.moved(travel);
        let traversal = Traversal {
            view: &view,
            area: &area,
            careful,
        };
        if careful {
            let around = at_destination.inflate([1.0; 3]);
            let (low, high) = (
                around.min.map(|value| value.floor() as i32),
                around.max.map(|value| value.floor() as i32),
            );
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    for z in low[2]..=high[2] {
                        if !traversal.possible([x, y, z], None, (false, false)) {
                            return false;
                        }
                    }
                }
            }
        }
        let fluids = (self.me.in_water, self.in_lava());
        blocks_intersected_between(
            start,
            end,
            &at_destination,
            &mut |pos, _, _| {
                area.intersects(&Aabb::of_block(pos))
                    || traversal.possible(pos, Some(travel), fluids)
            },
            &mut Vec::new(),
        )
    }

    fn air(&self, block: [i32; 3]) -> bool {
        self.me.world.block_state(self.me.level, block).is_air()
    }

    fn stop_in_place(&mut self) {
        MobCtx::stop_in_place(self);
    }
}

struct Traversal<'a> {
    view: &'a LevelView<'a>,
    area: &'a Aabb,
    careful: bool,
}

impl Traversal<'_> {
    fn possible(
        &self,
        pos: [i32; 3],
        travel: Option<[f64; 3]>,
        (through_water, through_lava): (bool, bool),
    ) -> bool {
        let state = self.view.world.block_state(self.view.level, pos);
        if state.is_air() {
            return true;
        }
        let shape = collision_shape(state, self.view, pos, &CollisionContext::empty());
        let clear = match travel {
            Some(travel) => {
                !collided_along_vector(self.area, travel, shape.moved_to_block(pos).boxes())
            }
            None => shape.is_empty(),
        };
        if !self.careful {
            return clear;
        }
        if state.is_in_tag(HAPPY_GHAST_AVOIDS) {
            return false;
        }
        let fluid = FluidState::of(state);
        let touched = match travel {
            Some(travel) => fluid
                .area(self.view, pos)
                .is_some_and(|area| collided_along_vector(self.area, travel, [area])),
            None => !fluid.is_empty(),
        };
        if touched && fluid.is_water() {
            return through_water;
        }
        if touched && fluid.is_lava() {
            return through_lava;
        }
        clear
    }
}
