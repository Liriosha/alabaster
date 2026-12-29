use calcite_data::entity_data_ids::{DOLPHIN_GOT_FISH, DOLPHIN_MOISTNESS_LEVEL};
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::EntityValue;
use calcite_random::RandomSource;

use super::super::ageable::{Ageable, in_item_tag};
use super::super::voice::{Voice, sound_id};
use crate::game::entities::data::SynchedData;
use crate::game::play::body::Body;
use crate::physics::Dimensions;

pub const SWIM_SOUND: &str = "minecraft:entity.dolphin.swim";
pub const SPLASH_SOUND: &str = "minecraft:entity.dolphin.splash";
pub const DOLPHIN: &str = "minecraft:dolphin";
pub const CLASS_NAME: &str = "Dolphin";
const BABY_SCALE: f32 = 0.65;
pub const BABY_DIMENSIONS: Dimensions = Dimensions {
    width: 0.9 * BABY_SCALE,
    height: 0.6 * BABY_SCALE,
    eye_height: 0.093_75,
};
pub const MAX_AIR: i32 = 4800;
pub const MAX_HEAD_ROT: i32 = 1;
pub const TREASURE_SEARCH_RADIUS: i32 = 50;
pub const TREASURE_STRUCTURES: &str = "minecraft:dolphin_located";
pub const EAT_SOUND: &str = "minecraft:entity.dolphin.eat";
pub const PLAY_SOUND: &str = "minecraft:entity.dolphin.play";
pub const JUMP_SOUND: &str = "minecraft:entity.dolphin.jump";
pub const ATTACK_SOUND: &str = "minecraft:entity.dolphin.attack";
const FISHES: &str = "minecraft:fishes";
const TOTAL_MOISTNESS: i32 = 2400;
const GOT_FISH_KEY: &str = "GotFish";
const MOISTNESS_KEY: &str = "Moistness";
const WATER_SPEED_KEPT: f64 = 0.9;
const IDLE_SINK: f64 = 0.005;
const FLOP_SPREAD: f32 = 0.2;
const FLOP_LIFT: f64 = 0.5;
const FLOP_TURN: f32 = 360.0;

#[derive(Default)]
pub struct Dolphin {
    pub ageable: Ageable,
    pub treasure_pos: Option<[i32; 3]>,
    pub treasure_probe: Option<([i32; 3], Option<[i32; 3]>)>,
    pub drops_held: bool,
}

pub enum Drying {
    Moist,
    Drying { hurt: bool },
}

impl Dolphin {
    pub fn voice(voice: Voice, in_water: bool) -> Option<u32> {
        let name = match voice {
            Voice::Ambient if in_water => "minecraft:entity.dolphin.ambient_water",
            Voice::Ambient => "minecraft:entity.dolphin.ambient",
            Voice::Hurt => "minecraft:entity.dolphin.hurt",
            Voice::Death => "minecraft:entity.dolphin.death",
            Voice::Eat | Voice::Step => return None,
        };
        Some(sound_id(name))
    }

    pub fn save(data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
        put(GOT_FISH_KEY, Tag::Byte(i8::from(got_fish(data))));
        put(MOISTNESS_KEY, Tag::Int(moistness(data)));
    }

    pub fn load(tag: &Compound, data: &mut SynchedData) {
        set_got_fish(data, tag.boolean(GOT_FISH_KEY).unwrap_or(false));
        set_moistness(data, tag.int(MOISTNESS_KEY).unwrap_or(TOTAL_MOISTNESS));
    }

    pub fn probe_needed(&self, data: &SynchedData, block: [i32; 3]) -> bool {
        got_fish(data)
            && self
                .treasure_probe
                .is_none_or(|(origin, _)| origin != block)
    }

    pub fn probed(&self, block: [i32; 3]) -> Option<[i32; 3]> {
        self.treasure_probe
            .filter(|(origin, _)| *origin == block)
            .and_then(|(_, found)| found)
    }
}

pub fn got_fish(data: &SynchedData) -> bool {
    data.boolean(DOLPHIN_GOT_FISH)
}

pub fn set_got_fish(data: &mut SynchedData, got: bool) {
    data.set(DOLPHIN_GOT_FISH, EntityValue::Bool(got));
}

fn moistness(data: &SynchedData) -> i32 {
    data.int(DOLPHIN_MOISTNESS_LEVEL)
}

fn set_moistness(data: &mut SynchedData, level: i32) {
    data.set(DOLPHIN_MOISTNESS_LEVEL, EntityValue::Int(level));
}

pub fn is_fish(item: u32) -> bool {
    in_item_tag(item, FISHES)
}

pub fn dry(data: &mut SynchedData, wet: bool) -> Drying {
    if wet {
        set_moistness(data, TOTAL_MOISTNESS);
        return Drying::Moist;
    }
    let level = moistness(data) - 1;
    set_moistness(data, level);
    Drying::Drying { hurt: level <= 0 }
}

pub fn flop(body: &mut Body, random: &mut impl RandomSource) {
    let dx = (random.next_float() * 2.0 - 1.0) * FLOP_SPREAD;
    let dz = (random.next_float() * 2.0 - 1.0) * FLOP_SPREAD;
    body.delta = [
        body.delta[0] + f64::from(dx),
        body.delta[1] + FLOP_LIFT,
        body.delta[2] + f64::from(dz),
    ];
    body.rotation[0] = random.next_float() * FLOP_TURN;
    body.on_ground = false;
    body.needs_sync = true;
}

pub fn after_water_move(body: &mut Body, targeting: bool) {
    body.delta = body.delta.map(|axis| axis * WATER_SPEED_KEPT);
    if !targeting {
        body.delta[1] -= IDLE_SINK;
    }
}
