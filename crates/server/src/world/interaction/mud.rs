use std::sync::LazyLock;

use calcite_data::{BlockState, Direction};
use calcite_items::ItemStack;
use calcite_random::RandomSource;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, named, sound_event};
use super::super::game_events::Context;
use super::{Effect, ParticleEffect, has_tag, is_water_potion};

const CONVERTIBLE_TO_MUD: &str = "minecraft:convertible_to_mud";
const FLUID_PLACE: &str = "minecraft:fluid_place";
const SPLASHES: i32 = 5;
const SPLASH_SPEED: f32 = 1.0;

static MUD: LazyLock<BlockState> = LazyLock::new(|| named("minecraft:mud").default_state());
static GENERIC_SPLASH: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:entity.generic.splash"));
static BOTTLE_EMPTY: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:item.bottle.empty"));
static SPLASH: LazyLock<i32> = LazyLock::new(|| calcite_data::particle_id("minecraft:splash"));

impl Level {
    pub fn pour_water_bottle(&mut self, pos: Pos, face: Direction, bottle: &ItemStack) -> bool {
        if face == Direction::Down
            || !has_tag(self.block(pos), CONVERTIBLE_TO_MUD)
            || !is_water_potion(bottle)
        {
            return false;
        }
        self.play_sound(*GENERIC_SPLASH, pos, 1.0, 1.0);
        let [x, y, z] = pos.map(f64::from);
        for _ in 0..SPLASHES {
            let position = [
                x + self.random.next_double(),
                y + 1.0,
                z + self.random.next_double(),
            ];
            self.queue_effect(Effect::Particle(ParticleEffect {
                kind: *SPLASH,
                position,
                spread: [0.0; 3],
                speed: SPLASH_SPEED,
                count: 1,
            }));
        }
        self.play_sound(*BOTTLE_EMPTY, pos, 1.0, 1.0);
        self.block_game_event(FLUID_PLACE, pos, Context::default());
        self.set_block(pos, *MUD, UPDATE_ALL);
        true
    }
}
