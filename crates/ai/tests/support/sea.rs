use calcite_ai::{
    Controls, FleeRoom, Fluid, Glimpse, Home, MobView, PlayerGlimpse, Sensing, SquidMotion,
    SquidView,
};
use calcite_random::LegacyRandom;

use super::{TestMob, obstacle};

const MIN_Y: i32 = -64;
const MAX_Y: i32 = 319;
const SEA_TOP: i32 = 6;
const PLAYER_EYE: f32 = 1.62;
const PLAYER_SIZE: [f32; 2] = [0.6, 1.8];

pub struct Sea {
    pub id: i32,
    pub tick_count: i32,
    pub no_action_time: i32,
    pub body: TestMob,
    pub controls: Controls,
    pub sensing: Sensing,
    pub random: LegacyRandom,
    pub script: LegacyRandom,
    pub motion: SquidMotion,
    pub in_water: bool,
    pub alive: bool,
    pub levitation: Option<i32>,
    pub hurt_by: bool,
    pub attacker: [f64; 3],
    pub delta: [f64; 3],
}

pub fn flooded(block: [i32; 3]) -> FleeRoom {
    let [x, y, z] = block;
    if !(MIN_Y..=MAX_Y).contains(&y) || y >= SEA_TOP {
        return FleeRoom::Air;
    }
    if y < 0 || y == 0 && obstacle(x, z) == 0 {
        return FleeRoom::Blocked;
    }
    FleeRoom::Water
}

impl MobView for Sea {
    type Body = TestMob;

    fn body(&self) -> &TestMob {
        &self.body
    }

    fn parts(&mut self) -> (&mut TestMob, &mut Controls) {
        (&mut self.body, &mut self.controls)
    }

    fn sensing(&mut self) -> &mut Sensing {
        &mut self.sensing
    }

    fn random(&mut self) -> &mut LegacyRandom {
        &mut self.random
    }

    fn id(&self) -> i32 {
        self.id
    }

    fn tick_count(&self) -> i32 {
        self.tick_count
    }

    fn no_action_time(&self) -> i32 {
        self.no_action_time
    }

    fn set_no_action_time(&mut self, ticks: i32) {
        self.no_action_time = ticks;
    }

    fn has_controlling_passenger(&self) -> bool {
        false
    }

    fn leashed(&self) -> bool {
        false
    }

    fn water_malus(&self) -> f32 {
        0.0
    }

    fn set_water_malus(&mut self, _malus: f32) {}

    fn carries(&self, _player: &PlayerGlimpse) -> bool {
        false
    }

    fn tempt_range(&self) -> f64 {
        0.0
    }

    fn players(&self) -> &[PlayerGlimpse] {
        &[]
    }

    fn glimpse(&self, _id: i32) -> Option<Glimpse> {
        None
    }

    fn line_of_sight(&self, _target: &Glimpse) -> bool {
        false
    }

    fn navigation_done(&self) -> bool {
        true
    }

    fn stop_navigation(&mut self) {}

    fn move_to(&mut self, _target: [f64; 3], _speed: f64) -> bool {
        false
    }

    fn move_to_entity(&mut self, _target: i32, _speed: f64) -> bool {
        false
    }

    fn move_to_seen(&mut self, _seen: &Glimpse, _speed: f64) -> bool {
        false
    }

    fn tick_navigation(&mut self) {}

    fn fluid_height(&self, _fluid: Fluid) -> f64 {
        0.0
    }

    fn fluid_jump_threshold(&self) -> f64 {
        0.0
    }

    fn in_lava(&self) -> bool {
        false
    }

    fn in_water(&self) -> bool {
        self.in_water
    }

    fn on_fire(&self) -> bool {
        false
    }

    fn hurt_by_panic_cause(&self) -> bool {
        false
    }

    fn water_nearby(&self, _horizontal: i32) -> Option<[i32; 3]> {
        None
    }

    fn home(&self) -> Option<Home> {
        None
    }

    fn outside_build_height(&self, y: i32) -> bool {
        !(MIN_Y..=MAX_Y).contains(&y)
    }

    fn max_y(&self) -> i32 {
        MAX_Y
    }

    fn stable_destination(&self, _block: [i32; 3]) -> bool {
        false
    }

    fn has_malus(&mut self, _block: [i32; 3]) -> bool {
        false
    }

    fn walk_target_value(&self, _block: [i32; 3]) -> f32 {
        0.0
    }

    fn is_water(&self, block: [i32; 3]) -> bool {
        flooded(block) == FleeRoom::Water
    }

    fn is_solid(&self, block: [i32; 3]) -> bool {
        flooded(block) == FleeRoom::Blocked
    }

    fn bright_outside(&self) -> bool {
        true
    }

    fn ground_navigation(&self) -> bool {
        false
    }
}

impl SquidView for Sea {
    fn has_movement_vector(&self) -> bool {
        self.motion.moving()
    }

    fn set_movement_vector(&mut self, vector: [f64; 3]) {
        self.motion.movement_vector = vector;
    }

    fn hurt_by_mob(&self) -> Option<Glimpse> {
        self.hurt_by.then(|| Glimpse {
            id: 20,
            position: self.attacker,
            eye_y: self.attacker[1] + f64::from(PLAYER_EYE),
            rotation: [0.0; 2],
            alive: true,
            size: PLAYER_SIZE,
        })
    }

    fn flee_room(&self, block: [i32; 3]) -> FleeRoom {
        flooded(block)
    }
}
