use std::collections::{HashMap, HashSet};

use calcite_ai::{
    Controlled, DolphinView, MobView, MotionView, Ridden, RiddenFollowerView, Rider, body_box,
    boxes_intersect,
};
use calcite_java::mth;
use calcite_random::LegacyRandom;

use super::bits;
use super::world::{World, bits64};

const SEA_TOP: i32 = 6;
const MIN_Y: i32 = -64;
const MIN_INPUT: f64 = 1.0e-7;
const NORMALIZE_EPSILON: f64 = 1.0e-5f32 as f64;
const DEGREES_TO_RADIANS: f32 = (std::f64::consts::PI / 180.0) as f32;
const GRACE_TICKS: i32 = 100;
const JUMP_VOLUME_PITCH: f32 = 1.0;

const BOAT_SIZE: [f32; 2] = [0.9, 0.9];
const MOVED: f64 = 1.0e-5f32 as f64;

pub struct Boat {
    pub id: i32,
    pub position: [f64; 3],
    pub rider: Option<i32>,
}

pub struct Pod {
    pub air: i32,
    pub swimmers: HashSet<i32>,
    pub level_random: LegacyRandom,
    pub boats: Vec<Boat>,
    pub riding: HashSet<i32>,
    pub speeds: HashMap<i32, [f64; 3]>,
}

impl Default for Pod {
    fn default() -> Pod {
        Pod {
            air: 300,
            swimmers: HashSet::new(),
            level_random: LegacyRandom::new(0),
            boats: Vec::new(),
            riding: HashSet::new(),
            speeds: HashMap::new(),
        }
    }
}

fn input_vector(input: [f32; 3], speed: f32, y_rot: f32) -> [f64; 3] {
    let input = input.map(f64::from);
    let length = input.iter().map(|axis| axis * axis).sum::<f64>();
    if length < MIN_INPUT {
        return [0.0; 3];
    }
    let direction = if length > 1.0 {
        let distance = length.sqrt();
        if distance < NORMALIZE_EPSILON {
            [0.0; 3]
        } else {
            input.map(|axis| axis / distance)
        }
    } else {
        input
    };
    let [x, y, z] = direction.map(|axis| axis * f64::from(speed));
    let angle = f64::from(y_rot * DEGREES_TO_RADIANS);
    let (sin, cos) = (f64::from(mth::sin(angle)), f64::from(mth::cos(angle)));
    [x * cos - z * sin, y, z * cos + x * sin]
}

fn open_air([_, y, _]: [i32; 3]) -> bool {
    !(MIN_Y..SEA_TOP).contains(&y)
}

impl MotionView for World {
    fn move_relative(&mut self, speed: f32) {
        let body = &self.body;
        let push = input_vector([body.xxa, body.yya, body.zza], speed, body.y_rot);
        self.body.push(push);
    }

    fn move_self(&mut self) {
        let [x, y, z] = self.body.delta;
        self.events
            .push(format!("move {} {} {}", bits64(x), bits64(y), bits64(z)));
    }
}

impl RiddenFollowerView for World {
    fn controlling_riders(&self, _ridden: Ridden, inflate: f64) -> Vec<Rider> {
        let [low, high] = body_box(self.body.position, [self.body.width, self.body.height]);
        let area = [
            low.map(|axis| axis - inflate),
            high.map(|axis| axis + inflate),
        ];
        let pod = &self.hunt.pod;
        pod.boats
            .iter()
            .filter(|boat| boxes_intersect(area, body_box(boat.position, BOAT_SIZE)))
            .filter_map(|boat| boat.rider.and_then(|id| self.rider(id)))
            .collect()
    }

    fn rider(&self, id: i32) -> Option<Rider> {
        let player = self.players.iter().find(|player| player.id == id)?;
        let pod = &self.hunt.pod;
        let [x, _, z] = pod.speeds.get(&id).copied().unwrap_or([0.0; 3]);
        Some(Rider {
            glimpse: player.glimpse().glimpse,
            passenger: pod.riding.contains(&id),
            moved_recently: (x * x + z * z).sqrt().abs() > MOVED,
        })
    }
}

impl DolphinView for World {
    fn air_supply(&self) -> i32 {
        self.hunt.pod.air
    }

    fn gives_air(&self, block: [i32; 3]) -> bool {
        open_air(block)
    }

    fn liquid_to_find(&self, block: [i32; 3]) -> bool {
        self.is_water(block)
    }

    fn blocks_jump(&self, _block: [i32; 3]) -> bool {
        false
    }

    fn is_air(&self, block: [i32; 3]) -> bool {
        open_air(block)
    }

    fn jump_sound(&mut self) {
        self.events
            .push(format!("sound {}", bits(JUMP_VOLUME_PITCH)));
    }

    fn swimming(&self, player: i32) -> bool {
        self.hunt.pod.swimmers.contains(&player)
    }

    fn give_dolphins_grace(&mut self, player: i32) {
        self.events
            .push(format!("grace {player} {GRACE_TICKS} {}", self.id));
    }

    fn level_random(&mut self) -> &mut LegacyRandom {
        &mut self.hunt.pod.level_random
    }
}
