use std::collections::HashSet;

use calcite_ai::brain::BrainView;
use calcite_ai::brain::keys::PLAY_DEAD_TICKS;
use calcite_ai::brain::mobs::axolotl::{AxolotlView, update_activity};

use super::brain::PIG_KIND;
use super::frog::SLIME_KIND;
use super::world::World;

pub const AXOLOTL_KIND: u32 = 8;
pub const TROPICAL_FISH_BUCKET: u32 = 5;
const ALWAYS_HOSTILES: &str = "minecraft:axolotl_always_hostiles";
const HUNT_TARGETS: &str = "minecraft:axolotl_hunt_targets";

#[derive(Default)]
pub struct Tank {
    pub on: bool,
    pub playing_dead: bool,
    pub water: HashSet<i32>,
}

pub fn after_brain(world: &mut World) {
    update_activity(world);
    let playing = world
        .memories()
        .get_copy(PLAY_DEAD_TICKS)
        .is_some_and(|ticks| ticks > 0);
    if playing != world.thinking.tank.playing_dead {
        world.events.push(format!("playingDead {playing}"));
    }
    world.thinking.tank.playing_dead = playing;
    world.controls.held = playing;
}

impl AxolotlView for World {
    fn living_in_water(&self, id: i32) -> bool {
        self.thinking.tank.water.contains(&id)
    }

    fn kind_in_tag(&self, kind: u32, tag: &str) -> bool {
        kind == SLIME_KIND && tag == ALWAYS_HOSTILES || kind == PIG_KIND && tag == HUNT_TARGETS
    }

    fn water_at(&self, block: [i32; 3]) -> bool {
        self.thinking.pond.water(block)
    }

    fn regenerate(&mut self) {
        self.events
            .push("effect minecraft:regeneration 200 0".to_owned());
    }

    fn slaying_player(&self, _target: i32) -> Option<i32> {
        None
    }

    fn player_within(&self, _player: i32, _inflate: f64) -> bool {
        false
    }

    fn apply_supporting_effects(&mut self, _player: i32) {}
}
