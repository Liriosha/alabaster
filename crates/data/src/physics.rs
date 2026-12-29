use crate::BlockState;
use crate::generated::{BLOCK_FACTORS, STATE_PHYSICS};
use crate::tag_flags;

const FLUID: u16 = 1;
const FULL_UP_FACE: u16 = 2;
const LARGE_COLLISION: u16 = 4;
const LIQUID_BLOCK: u16 = 8;
const DYNAMIC_SHAPE: u16 = 16;
const AIR: u16 = 32;
const CUBE: u16 = 64;
const FENCE_GATE: u16 = 128;
const WATER_SPEED: u16 = 256;

impl BlockState {
    pub fn friction(self) -> f32 {
        self.factors()[0]
    }

    pub fn speed_factor(self) -> f32 {
        self.factors()[1]
    }

    pub fn jump_factor(self) -> f32 {
        self.factors()[2]
    }

    fn factors(self) -> [f32; 3] {
        BLOCK_FACTORS[usize::from(STATE_PHYSICS[usize::from(self.id())].1)]
    }

    pub fn has_fluid(self) -> bool {
        self.flag(FLUID)
    }

    pub fn has_full_up_face(self) -> bool {
        self.flag(FULL_UP_FACE)
    }

    pub fn has_large_collision_shape(self) -> bool {
        self.flag(LARGE_COLLISION)
    }

    pub fn is_liquid_block(self) -> bool {
        self.flag(LIQUID_BLOCK)
    }

    pub fn has_dynamic_shape(self) -> bool {
        self.flag(DYNAMIC_SHAPE)
    }

    pub fn is_air(self) -> bool {
        self.flag(AIR)
    }

    pub fn has_cube_collision(self) -> bool {
        self.flag(CUBE)
    }

    pub fn is_fence(self) -> bool {
        self.tag_flag(tag_flags::FENCES)
    }

    pub fn is_wall_or_fence_gate(self) -> bool {
        self.tag_flag(tag_flags::WALLS) || self.flag(FENCE_GATE)
    }

    pub fn keeps_own_speed_factor(self) -> bool {
        self.flag(WATER_SPEED)
    }

    fn flag(self, flag: u16) -> bool {
        STATE_PHYSICS[usize::from(self.id())].0 & flag != 0
    }
}
