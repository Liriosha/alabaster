use std::sync::LazyLock;

use calcite_data::{Block, GameEvent};
use calcite_random::RandomSource;
use calcite_worldgen::feature::SculkConfig;

use super::super::Level;
use super::super::block_entities::Data;
use super::super::blocks::{Pos, UPDATE_ALL, named, sound_event};
use super::super::interaction::{Effect, ParticleEffect, with_bool};
use super::{CatalystKill, Context, Dying, containing};

const ENTITY_DIE: &str = "minecraft:entity_die";
const BLOOM: &str = "bloom";
const PULSE_TICKS: i32 = 8;
const CURSOR_LIFT: f64 = 0.5;
const SOUL_HEIGHT: f64 = 1.15;
const SOUL_COUNT: i32 = 2;
const SOUL_SPREAD: [f32; 3] = [0.2, 0.0, 0.2];
const BLOOM_VOLUME: f32 = 2.0;
const BLOOM_PITCH: f32 = 0.6;
const BLOOM_PITCH_SPREAD: f32 = 0.4;

static CATALYST: LazyLock<Block> = LazyLock::new(|| named("minecraft:sculk_catalyst"));
static SCULK_SOUL: LazyLock<i32> =
    LazyLock::new(|| calcite_data::particle_id("minecraft:sculk_soul"));
static BLOOM_SOUND: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.sculk_catalyst.bloom"));

impl Level {
    pub(super) fn catalyst_heard(
        &mut self,
        pos: Pos,
        event: GameEvent,
        context: Context,
        position: [f64; 3],
        consumed: bool,
    ) -> bool {
        if event != GameEvent::named(ENTITY_DIE) || consumed {
            return false;
        }
        let (Some(dying), Some(source)) = (context.dying, context.source) else {
            return false;
        };
        self.feed_catalyst(pos, (dying, source.uuid), position);
        self.bloom(pos);
        true
    }

    pub fn catalyst_hears_death(&self, position: [f64; 3]) -> bool {
        self.listeners_in_range(GameEvent::named(ENTITY_DIE), position)
            .iter()
            .any(|visit| visit.kind.by_distance())
    }

    fn feed_catalyst(&mut self, pos: Pos, (dying, victim): (Dying, u128), position: [f64; 3]) {
        if dying.experience <= 0 {
            return;
        }
        let [x, y, z] = position;
        let start = containing([x, y + CURSOR_LIFT, z]);
        if let Some(Data::SculkCatalyst(catalyst)) =
            self.block_entity_mut(pos).map(|entity| &mut entity.data)
        {
            catalyst.spreader.add_cursors(start, dying.experience);
        }
        if let Some(killer) = dying.killer {
            self.queue_effect(Effect::CatalystKill(CatalystKill {
                killer,
                victim,
                blow: dying.blow,
            }));
        }
    }

    fn bloom(&mut self, pos: Pos) {
        self.set_block(
            pos,
            with_bool(CATALYST.default_state(), BLOOM, true),
            UPDATE_ALL,
        );
        self.schedule_tick(pos, *CATALYST, PULSE_TICKS);
        let [x, y, z] = pos.map(f64::from);
        self.queue_effect(Effect::Particle(ParticleEffect {
            kind: *SCULK_SOUL,
            position: [x + 0.5, y + SOUL_HEIGHT, z + 0.5],
            spread: SOUL_SPREAD,
            speed: 0.0,
            count: SOUL_COUNT,
        }));
        let pitch = BLOOM_PITCH + self.random.next_float() * BLOOM_PITCH_SPREAD;
        self.play_sound(*BLOOM_SOUND, pos, BLOOM_VOLUME, pitch);
    }

    pub(in crate::world) fn sculk_catalyst_tick(
        &mut self,
        state: calcite_data::BlockState,
        pos: Pos,
    ) {
        if super::super::interaction::is_true(state, BLOOM) {
            self.set_block(pos, with_bool(state, BLOOM, false), UPDATE_ALL);
        }
    }

    pub(in crate::world) fn tick_catalyst(&mut self, pos: Pos) {
        let Some(Data::SculkCatalyst(catalyst)) =
            self.block_entity_mut(pos).map(|entity| &mut entity.data)
        else {
            return;
        };
        if catalyst.spreader.cursors.is_empty() {
            return;
        }
        let mut spreader = std::mem::take(&mut catalyst.spreader);
        let config = SculkConfig::level();
        self.grow_feature(|growing, random| {
            spreader.update_cursors(growing, random, pos, true, &config)
        });
        if let Some(Data::SculkCatalyst(catalyst)) =
            self.block_entity_mut(pos).map(|entity| &mut entity.data)
        {
            catalyst.spreader = spreader;
        }
    }
}

pub fn is_catalyst(block: Block) -> bool {
    block == *CATALYST
}
