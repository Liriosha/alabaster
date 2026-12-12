use calcite_ai::brain::{
    Behavior, Brain, BrainBody, BrainMob, BrainView, Category, DamageTag, Hurt, Living, MemoryKind,
    MemoryValue, Mind, Seer, Sensor, targetable,
};
use calcite_ai::{CombatView, MobView};
use calcite_random::{LegacyRandom, RandomSource};

use super::world::{World, bits64, pig_box};

pub const PIG_KIND: u32 = 1;
pub const PLAYER_KIND: u32 = 2;
pub const ZOMBIE_KIND: u32 = 3;
pub const VILLAGER_KIND: u32 = 4;
pub const GOLEM_KIND: u32 = 5;
const PIG_EYE: f64 = 0.765;
const PLAYER_EYE: f64 = 1.62;
const PLAYER_HALF_WIDTH: f64 = 0.3;
const PLAYER_HEIGHT: f64 = 1.8;
const INITIAL_SENSOR_RANGE: f64 = 16.0;
const PATH_ODDS: i32 = 5;
pub const OVERWORLD: &str = "minecraft:overworld";

pub type TestBrain = Brain<dyn Behavior<World>, dyn Sensor<World>>;

pub struct Thinking {
    pub mind: Mind,
    pub brain: Option<TestBrain>,
    pub level_random: LegacyRandom,
    pub time: i64,
    pub sensor_range: f64,
    pub reaches: bool,
    pub path_target: [f64; 3],
    pub shuffle: LegacyRandom,
    pub jump_boost: f32,
    pub pond: super::frog::Pond,
    pub tank: super::axolotl::Tank,
    pub burrow: super::sniffer::Burrow,
    pub sure_paths: bool,
}

impl Default for Thinking {
    fn default() -> Thinking {
        Thinking {
            mind: Mind::default(),
            brain: None,
            level_random: LegacyRandom::new(0),
            time: 0,
            sensor_range: INITIAL_SENSOR_RANGE,
            reaches: true,
            path_target: [0.0; 3],
            shuffle: LegacyRandom::new(0),
            jump_boost: 0.0,
            pond: super::frog::Pond::default(),
            tank: super::axolotl::Tank::default(),
            burrow: super::sniffer::Burrow::default(),
            sure_paths: false,
        }
    }
}

fn intersects(a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3])) -> bool {
    (0..3).all(|axis| a.0[axis] < b.1[axis] && a.1[axis] > b.0[axis])
}

fn player_box([x, y, z]: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    (
        [x - PLAYER_HALF_WIDTH, y, z - PLAYER_HALF_WIDTH],
        [
            x + PLAYER_HALF_WIDTH,
            y + PLAYER_HEIGHT,
            z + PLAYER_HALF_WIDTH,
        ],
    )
}

impl World {
    pub fn think(&mut self) {
        if let Some(mut brain) = self.thinking.brain.take() {
            brain.tick(self);
            self.thinking.brain = Some(brain);
        }
    }
}

impl BrainView for World {
    fn mind(&self) -> &Mind {
        &self.thinking.mind
    }

    fn mind_mut(&mut self) -> &mut Mind {
        &mut self.thinking.mind
    }

    fn level_random(&mut self) -> &mut LegacyRandom {
        &mut self.thinking.level_random
    }

    fn game_time(&self) -> i64 {
        self.thinking.time
    }

    fn update_sensor_ranges(&mut self) {
        self.thinking.sensor_range = CombatView::follow_range(self);
    }
}

impl BrainBody for World {
    fn position(&self) -> [f64; 3] {
        self.body.position
    }

    fn baby(&self) -> bool {
        self.age < 0
    }

    fn dimension(&self) -> String {
        OVERWORLD.to_owned()
    }
}

impl Seer for World {
    fn me(&self) -> i32 {
        self.id
    }

    fn remember_for(&mut self, _other: i32, _kind: MemoryKind, _value: Option<MemoryValue>) {}

    fn living(&self, id: i32) -> Option<Living> {
        if let Some(player) = self.players.iter().find(|player| player.id == id) {
            let glimpse = player.glimpse();
            return Some(Living {
                glimpse: glimpse.glimpse,
                kind: PLAYER_KIND,
                category: Category::Misc,
                seen_by_anyone: glimpse.seen_by_anyone,
                visibility: glimpse.visibility,
                spectator: glimpse.spectator,
                eye_height: PLAYER_EYE,
                baby: false,
                panicking: false,
            });
        }
        let pig = self.pigs.iter().find(|pig| pig.id == id)?;
        Some(Living {
            glimpse: self.glimpse(id)?,
            kind: self.hunt.kinds.get(&id).copied().unwrap_or(PIG_KIND),
            category: Category::Creature,
            seen_by_anyone: pig.alive,
            visibility: 1.0,
            spectator: false,
            eye_height: PIG_EYE,
            baby: pig.age < 0,
            panicking: pig.panicking,
        })
    }

    fn has_passenger(&self, _id: i32) -> bool {
        false
    }

    fn sees(&mut self, target: &Living) -> bool {
        targetable(self, target)
    }
}

impl BrainMob for World {
    fn kind(&self) -> u32 {
        if self.thinking.burrow.on {
            super::sniffer::SNIFFER_KIND
        } else if self.thinking.tank.on {
            super::axolotl::AXOLOTL_KIND
        } else if self.thinking.pond.on {
            super::frog::FROG_KIND
        } else {
            PIG_KIND
        }
    }

    fn damage_is(&self, _damage_type: u32, _tag: DamageTag) -> bool {
        false
    }

    fn panic_water(&self) -> Option<[i32; 3]> {
        None
    }

    fn tempting(&self, item: u32) -> bool {
        if self.thinking.burrow.on {
            item == super::sniffer::TORCHFLOWER_SEEDS
        } else if self.thinking.tank.on {
            item == super::axolotl::TROPICAL_FISH_BUCKET
        } else if self.thinking.pond.on {
            item == super::frog::SLIME_BALL
        } else {
            item == super::CARROT
        }
    }

    fn holding_usable_ranged_weapon(&self) -> bool {
        false
    }

    fn ranged_weapon_range(&self) -> Option<i32> {
        None
    }

    fn living_by_uuid(&self, _uuid: u128) -> Option<(Living, bool)> {
        None
    }

    fn forgive_dead_players(&self) -> bool {
        true
    }

    fn sensor_range(&self) -> f64 {
        self.thinking.sensor_range
    }

    fn living_near(&self, inflate: f64) -> Vec<i32> {
        let (low, high) = pig_box(self.body.position);
        let area = (
            low.map(|axis| axis - inflate),
            high.map(|axis| axis + inflate),
        );
        let pigs = self
            .pigs
            .iter()
            .filter(|pig| pig.alive && intersects(area, pig_box(pig.position)))
            .map(|pig| pig.id);
        let players = self
            .players
            .iter()
            .filter(|player| player.alive && intersects(area, player_box(player.position)))
            .map(|player| player.id);
        pigs.chain(players).collect()
    }

    fn last_damage(&self) -> Option<Hurt> {
        None
    }

    fn path_to_block(&mut self, [x, y, z]: [i32; 3], accuracy: i32) -> Option<bool> {
        let found = self.thinking.sure_paths || self.script.next_int_bounded(PATH_ODDS) != 0;
        self.events
            .push(format!("createPath {x} {y} {z} {accuracy} {found}"));
        if !found {
            return None;
        }
        self.thinking.path_target = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        Some(self.thinking.reaches)
    }

    fn path_to_point(&mut self, target: [f64; 3], accuracy: i32) -> Option<bool> {
        self.path_to_block(target.map(|axis| axis.floor() as i32), accuracy)
    }

    fn follow_found_path(&mut self, speed: f64) -> bool {
        self.events.push(format!("follow true {}", bits64(speed)));
        self.navigating = true;
        self.target = self.thinking.path_target;
        self.speed = speed;
        true
    }

    fn path_id(&self) -> Option<u64> {
        self.navigating.then_some(1)
    }

    fn found_path_id(&self) -> Option<u64> {
        Some(1)
    }

    fn remember_path(&mut self, _id: Option<u64>) {}

    fn navigation_stuck(&self) -> bool {
        false
    }

    fn fluid_at(&self, block: [i32; 3]) -> bool {
        MobView::is_water(self, block)
    }
}
