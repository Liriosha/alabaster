use calcite_physics::{CollidingEntity, CollisionContext, VoxelShape, strider_liquid_shape};

use crate::path_type::{MalusTable, PathType};
use crate::pos::block_of;
use crate::world::Aabb;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobBody {
    pub position: [f64; 3],
    pub bounding_box: Aabb,
    pub width: f32,
    pub height: f32,
    pub on_ground: bool,
    pub in_water: bool,
    pub in_floatable_fluid: bool,
    pub stands_on_lava: bool,
    pub walks_on_powder_snow: bool,
    pub fall_distance: f64,
    pub max_up_step: f32,
    pub max_fall_distance: i32,
}

impl MobBody {
    pub fn block_position(&self) -> [i32; 3] {
        block_of(self.position)
    }

    pub fn collision_context(&self) -> CollisionContext {
        let entity = CollidingEntity {
            fall_distance: self.fall_distance,
            walks_on_powder_snow: self.walks_on_powder_snow,
            living: true,
            stands_on_lava: self.stands_on_lava,
            liquid_shape: if self.stands_on_lava {
                strider_liquid_shape()
            } else {
                VoxelShape::empty()
            },
            ..CollidingEntity::new()
        };
        CollisionContext::of(entity, false, self.position[1], None)
    }
}

pub trait PathfinderMob {
    fn path_body(&self) -> MobBody;

    fn pathfinding_malus(&self, path_type: PathType) -> f32;

    fn set_pathfinding_malus(&mut self, path_type: PathType, malus: f32);

    fn on_pathfinding_start(&mut self) {}

    fn on_pathfinding_done(&mut self) {}

    fn creaking_home(&self) -> Option<[i32; 3]> {
        None
    }

    fn next_int(&mut self, bound: i32) -> i32;
}

pub(crate) struct MobView {
    pub body: MobBody,
    pub collision: CollisionContext,
    pub block: [i32; 3],
    pub malus: MalusTable,
    pub creaking_home: Option<[i32; 3]>,
}

impl MobView {
    pub fn read(mob: &impl PathfinderMob) -> MobView {
        let body = mob.path_body();
        MobView {
            body,
            collision: body.collision_context(),
            block: body.block_position(),
            malus: MalusTable::read(|path_type| mob.pathfinding_malus(path_type)),
            creaking_home: mob.creaking_home(),
        }
    }

    pub fn malus(&self, path_type: PathType) -> f32 {
        self.malus.get(path_type)
    }
}
