#![allow(dead_code)]

pub mod archer;
pub mod arthropod;
pub mod axolotl;
pub mod blaze;
pub mod brain;
pub mod brain_script;
pub mod caravan;
pub mod cat;
pub mod combat;
pub mod crossbow;
pub mod dolphin;
pub mod drowned;
pub mod fox;
pub mod frog;
pub mod ghast;
pub mod grazer;
pub mod hands;
pub mod hopper;
pub mod horse;
pub mod items;
pub mod leaper;
pub mod pack;
pub mod panda;
pub mod parrot;
pub mod phantom;
pub mod school;
pub mod sea;
pub mod sniffer;
pub mod snow;
pub mod spear;
pub mod trader;
pub mod village;
pub mod witch;
pub mod world;

use std::collections::HashMap;

use calcite_ai::Controlled;
use calcite_random::{LegacyRandom, RandomSource};

const EYE_HEIGHT: f32 = 0.765;
const WIDTH: f32 = 0.9;
const HEAD_X_LIMIT: i32 = 40;
const HEAD_Y_LIMIT: i32 = 75;
const HEAD_SPEED: i32 = 10;
const MAX_PITCH: f32 = 90.0;
const FULL_TURN: f32 = 360.0;
const STONE_TOP: f64 = 1.0;
const SLAB_TOP: f64 = 0.5;
const CARPET_TOP: f64 = 0.0625;
const OBSTACLE_KINDS: i32 = 7;
const GARDEN_SPACING: i32 = 3;
const CARROT_SPREAD: i32 = 10;
const RIPE_CARROT: i32 = 7;

pub const STICK: u32 = 1;
pub const CARROT: u32 = 2;
pub const CARROT_ON_A_STICK: u32 = 3;

pub fn angle(script: &mut LegacyRandom) -> f32 {
    (script.next_float() - 0.5) * 720.0
}

pub fn offset(script: &mut LegacyRandom, spread: f64) -> f64 {
    (script.next_double() - 0.5) * spread
}

pub fn item(kind: i32) -> u32 {
    match kind {
        0 => 0,
        1 => CARROT,
        2 => CARROT_ON_A_STICK,
        _ => STICK,
    }
}

pub fn pitch(x_rot: f32) -> f32 {
    (x_rot % 360.0).clamp(-90.0, 90.0)
}

pub fn bits(value: f32) -> String {
    (value.to_bits() as i32).to_string()
}

pub fn garden(x: i32, z: i32) -> bool {
    x.wrapping_add(z.wrapping_mul(2)).rem_euclid(GARDEN_SPACING) == 0
}

pub fn carrot_age(x: i32, z: i32) -> i32 {
    x.wrapping_mul(5)
        .wrapping_add(z)
        .rem_euclid(CARROT_SPREAD)
        .min(RIPE_CARROT)
}

pub fn obstacle(x: i32, z: i32) -> i32 {
    x.wrapping_mul(31)
        .wrapping_add(z.wrapping_mul(17))
        .rem_euclid(OBSTACLE_KINDS)
}

pub struct TestMob {
    pub position: [f64; 3],
    pub old: [f64; 3],
    pub y_rot: f32,
    pub x_rot: f32,
    pub y_head_rot: f32,
    pub y_body_rot: f32,
    pub speed: f32,
    pub zza: f32,
    pub xxa: f32,
    pub jumping: bool,
    pub movement_speed: f64,
    pub step: f32,
    pub ground: bool,
    pub navigating: bool,
    pub only_stone: bool,
    pub garden: bool,
    pub eye_height: f32,
    pub width: f32,
    pub height: f32,
    pub head_x_limit: i32,
    pub head_y_limit: i32,
    pub in_liquid: bool,
    pub solids: HashMap<[i32; 3], bool>,
    pub yya: f32,
    pub flying_speed: f64,
    pub no_gravity: bool,
    pub delta: [f64; 3],
    pub water: bool,
    pub eye_water: bool,
    pub old_rotation: [f32; 2],
    pub mob_passenger: bool,
    pub keeps_x_rot: bool,
    pub head_speed: i32,
}

impl TestMob {
    pub fn new() -> TestMob {
        TestMob {
            position: [0.5, 0.0, 0.5],
            old: [0.0; 3],
            y_rot: 0.0,
            x_rot: 0.0,
            y_head_rot: 0.0,
            y_body_rot: 0.0,
            speed: 0.0,
            zza: 0.0,
            xxa: 0.0,
            jumping: false,
            movement_speed: 0.25,
            step: 0.6,
            ground: false,
            navigating: false,
            only_stone: false,
            garden: false,
            eye_height: EYE_HEIGHT,
            width: WIDTH,
            height: WIDTH,
            head_x_limit: HEAD_X_LIMIT,
            head_y_limit: HEAD_Y_LIMIT,
            in_liquid: false,
            solids: HashMap::new(),
            yya: 0.0,
            flying_speed: 0.4,
            no_gravity: false,
            delta: [0.0; 3],
            water: false,
            eye_water: false,
            old_rotation: [0.0; 2],
            mob_passenger: false,
            keeps_x_rot: false,
            head_speed: HEAD_SPEED,
        }
    }
}

impl Controlled for TestMob {
    fn max_head_x_rot(&self) -> i32 {
        self.head_x_limit
    }

    fn max_head_y_rot(&self) -> i32 {
        self.head_y_limit
    }

    fn head_rot_speed(&self) -> i32 {
        self.head_speed
    }

    fn resets_x_rot_on_tick(&self) -> bool {
        !self.keeps_x_rot
    }

    fn position(&self) -> [f64; 3] {
        self.position
    }

    fn old_position(&self) -> [f64; 3] {
        self.old
    }

    fn old_view_rotation(&self) -> [f32; 2] {
        self.old_rotation
    }

    fn eye_y(&self) -> f64 {
        self.position[1] + f64::from(self.eye_height)
    }

    fn y_rot(&self) -> f32 {
        self.y_rot
    }

    fn set_y_rot(&mut self, y_rot: f32) {
        if y_rot.is_finite() {
            self.y_rot = y_rot;
        }
    }

    fn x_rot(&self) -> f32 {
        self.x_rot
    }

    fn set_x_rot(&mut self, x_rot: f32) {
        if x_rot.is_finite() {
            self.x_rot = (x_rot % FULL_TURN).clamp(-MAX_PITCH, MAX_PITCH);
        }
    }

    fn y_head_rot(&self) -> f32 {
        self.y_head_rot
    }

    fn set_y_head_rot(&mut self, y_head_rot: f32) {
        self.y_head_rot = y_head_rot;
    }

    fn y_body_rot(&self) -> f32 {
        self.y_body_rot
    }

    fn set_y_body_rot(&mut self, y_body_rot: f32) {
        self.y_body_rot = y_body_rot;
    }

    fn movement_speed(&self) -> f64 {
        self.movement_speed
    }

    fn flying_speed(&self) -> f64 {
        self.flying_speed
    }

    fn speed(&self) -> f32 {
        self.speed
    }

    fn set_speed(&mut self, speed: f32) {
        self.speed = speed;
        self.zza = speed;
    }

    fn set_yya(&mut self, yya: f32) {
        self.yya = yya;
    }

    fn set_no_gravity(&mut self, no_gravity: bool) {
        self.no_gravity = no_gravity;
    }

    fn delta_movement(&self) -> [f64; 3] {
        self.delta
    }

    fn push(&mut self, delta: [f64; 3]) {
        self.delta = [0, 1, 2].map(|axis| self.delta[axis] + delta[axis]);
    }

    fn in_water(&self) -> bool {
        self.water
    }

    fn eye_in_water(&self) -> bool {
        self.eye_water
    }

    fn set_zza(&mut self, zza: f32) {
        self.zza = zza;
    }

    fn set_xxa(&mut self, xxa: f32) {
        self.xxa = xxa;
    }

    fn set_jumping(&mut self, jumping: bool) {
        self.jumping = jumping;
    }

    fn on_ground(&self) -> bool {
        self.ground
    }

    fn in_liquid_and_affected(&self) -> bool {
        self.in_liquid
    }

    fn width(&self) -> f32 {
        self.width
    }

    fn height(&self) -> f32 {
        self.height
    }

    fn max_up_step(&self) -> f32 {
        self.step
    }

    fn carries_mob_passenger(&self) -> bool {
        self.mob_passenger
    }

    fn obstacle_top(&self, [x, y, z]: [i32; 3]) -> Option<f64> {
        if let Some(&solid) = self.solids.get(&[x, y, z]) {
            return solid.then_some(STONE_TOP);
        }
        match y {
            -1 => Some(STONE_TOP),
            0 if self.garden && garden(x, z) => None,
            0 => match obstacle(x, z) {
                0 => Some(STONE_TOP),
                _ if self.only_stone => None,
                1 => Some(SLAB_TOP),
                2 => Some(CARPET_TOP),
                _ => None,
            },
            _ => None,
        }
    }
}
