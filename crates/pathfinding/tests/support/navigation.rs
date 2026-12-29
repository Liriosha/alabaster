use calcite_data::{Block, BlockState};
use calcite_pathfinding::{
    MobBody, NavigationKind, NavigationLevel, NavigationMob, PathNavigation, PathType,
    PathfinderMob,
};

use super::level::{Layout, Region};
use super::mob::TestMob;

pub struct NavMob {
    pub mob: TestMob,
    pub liquid: bool,
    pub passenger: bool,
    pub follow_range: f64,
    pub speed: f32,
    pub wanted: [f64; 3],
    pub wanted_speed: f64,
}

impl PathfinderMob for NavMob {
    fn path_body(&self) -> MobBody {
        self.mob.path_body()
    }

    fn pathfinding_malus(&self, path_type: PathType) -> f32 {
        self.mob.pathfinding_malus(path_type)
    }

    fn set_pathfinding_malus(&mut self, path_type: PathType, malus: f32) {
        self.mob.set_pathfinding_malus(path_type, malus);
    }

    fn next_int(&mut self, bound: i32) -> i32 {
        self.mob.next_int(bound)
    }
}

impl NavigationMob for NavMob {
    fn follow_range(&self) -> f64 {
        self.follow_range
    }

    fn speed(&self) -> f32 {
        self.speed
    }

    fn is_in_liquid(&self) -> bool {
        self.liquid
    }

    fn is_passenger(&self) -> bool {
        self.passenger
    }

    fn set_wanted_position(&mut self, position: [f64; 3], speed_modifier: f64) {
        self.wanted = position;
        self.wanted_speed = speed_modifier;
    }
}

pub struct NavLevel<'a> {
    pub layout: &'a Layout,
    pub game_time: i64,
}

impl NavigationLevel for NavLevel<'_> {
    type Region<'b>
        = Region<'b>
    where
        Self: 'b;

    fn region(&self, from: [i32; 3], to: [i32; 3]) -> Region<'_> {
        Region::between(self.layout, from, to)
    }

    fn block_state(&self, x: i32, y: i32, z: i32) -> BlockState {
        if y < self.layout.min_y || y >= self.layout.min_y + self.layout.height {
            return Block::from_name("minecraft:void_air")
                .expect("void air is a block")
                .default_state();
        }
        self.layout.layout(x, y, z)
    }

    fn min_y(&self) -> i32 {
        self.layout.min_y
    }

    fn max_y(&self) -> i32 {
        self.layout.min_y + self.layout.height - 1
    }

    fn game_time(&self) -> i64 {
        self.game_time
    }

    fn has_chunk(&self, _chunk_x: i32, _chunk_z: i32) -> bool {
        true
    }

    fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
        self.layout.can_see_sky(x, y, z)
    }
}

pub fn kind(name: &str) -> NavigationKind {
    match name {
        "ground" => NavigationKind::Ground,
        "climber" => NavigationKind::WallClimber,
        "water" => NavigationKind::WaterBound {
            allow_breaching: false,
        },
        "dolphin" => NavigationKind::WaterBound {
            allow_breaching: true,
        },
        "flying" => NavigationKind::Flying,
        "amphibious" => NavigationKind::Amphibious,
        "strider" => NavigationKind::Strider,
        "turtle" => NavigationKind::Turtle,
        "frog" => NavigationKind::Frog,
        "creaking" => NavigationKind::Creaking,
        "warden" => NavigationKind::Warden,
        "bee" => NavigationKind::Bee,
        "baby_ghast" => NavigationKind::BabyHappyGhast,
        _ => panic!("unknown navigation {name}"),
    }
}

pub struct Navigator {
    pub mob: NavMob,
    pub navigation: PathNavigation,
}
