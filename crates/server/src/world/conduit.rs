use calcite_data::{Block, tags};
use calcite_nbt::{Compound, Tag};
use calcite_random::RandomSource;

use super::Level;
use super::block_entities::Data;
use super::blocks::{Pos, sound_event};

const SHAPE_PERIOD: i64 = 40;
const AMBIENT_PERIOD: i64 = 80;
const AMBIENT_SHORT_DELAY: i64 = 60;
const AMBIENT_SHORT_SPREAD: i32 = 40;
const MIN_ACTIVE_SIZE: usize = 16;
const MIN_HUNTING_SIZE: usize = 42;
const BLOCKS_PER_RANGE_STEP: usize = 7;
const RANGE_STEP: i32 = 16;
const FRAME_TAG: &str = "minecraft:conduit_effect_block";
const BLOCK_TAGS: &str = "minecraft:block";
const ACTIVATE: &str = "minecraft:block.conduit.activate";
const DEACTIVATE: &str = "minecraft:block.conduit.deactivate";
const AMBIENT: &str = "minecraft:block.conduit.ambient";
const AMBIENT_SHORT: &str = "minecraft:block.conduit.ambient.short";
const TARGET: &str = "Target";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conduit {
    pub target: Option<u128>,
    pub active: bool,
    pub next_ambient: i64,
}

impl Conduit {
    pub fn load(&self, tag: &Compound) -> Conduit {
        let target = match tag.get(TARGET) {
            Some(Tag::IntArray(parts)) if parts.len() == 4 => Some(
                parts
                    .iter()
                    .fold(0u128, |uuid, part| uuid << 32 | u128::from(*part as u32)),
            ),
            _ => None,
        };
        Conduit {
            target,
            ..self.clone()
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        if let Some(target) = self.target {
            let parts =
                [target >> 96, target >> 64, target >> 32, target].map(|part| part as u32 as i32);
            tag.insert(TARGET.to_owned(), Tag::IntArray(parts.to_vec()));
        }
    }
}

pub struct ConduitPulse {
    pub pos: Pos,
    pub range: i32,
    pub hunting: bool,
    pub target: Option<u128>,
}

impl Level {
    fn conduit_mut(&mut self, pos: Pos) -> Option<&mut Conduit> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::Conduit(conduit) => Some(conduit),
            _ => None,
        }
    }

    pub(in crate::world) fn tick_conduit(&mut self, pos: Pos) -> Option<ConduitPulse> {
        if self.game_time() % SHAPE_PERIOD == 0
            && let Some(pulse) = self.check_conduit_shape(pos)
        {
            return Some(pulse);
        }
        self.conduit_ambience(pos);
        None
    }

    pub fn conduit_ambience(&mut self, pos: Pos) {
        let game_time = self.game_time();
        let Some(conduit) = self.conduit_mut(pos).filter(|conduit| conduit.active) else {
            return;
        };
        let short = game_time > conduit.next_ambient;
        if game_time % AMBIENT_PERIOD == 0 {
            self.play_sound(sound_event(AMBIENT), pos, 1.0, 1.0);
        }
        if short {
            let next = game_time
                + AMBIENT_SHORT_DELAY
                + i64::from(self.random.next_int_bounded(AMBIENT_SHORT_SPREAD));
            if let Some(conduit) = self.conduit_mut(pos) {
                conduit.next_ambient = next;
            }
            self.play_sound(sound_event(AMBIENT_SHORT), pos, 1.0, 1.0);
        }
    }

    fn check_conduit_shape(&mut self, pos: Pos) -> Option<ConduitPulse> {
        let frame = self.conduit_frame(pos);
        let active = frame >= MIN_ACTIVE_SIZE;
        let conduit = self.conduit_mut(pos)?;
        let changed = conduit.active != active;
        conduit.active = active;
        let target = conduit.target;
        if changed {
            self.play_sound(
                sound_event(if active { ACTIVATE } else { DEACTIVATE }),
                pos,
                1.0,
                1.0,
            );
        }
        let range = (frame / BLOCKS_PER_RANGE_STEP) as i32 * RANGE_STEP;
        active.then_some(ConduitPulse {
            pos,
            range,
            hunting: frame >= MIN_HUNTING_SIZE,
            target,
        })
    }

    fn conduit_frame(&self, [x, y, z]: Pos) -> usize {
        let water = |offset: [i32; 3]| {
            self.block([x + offset[0], y + offset[1], z + offset[2]])
                .fluid()
                .is_water()
        };
        let inner = (-1..=1)
            .flat_map(|ox| (-1..=1).flat_map(move |oy| (-1..=1).map(move |oz| [ox, oy, oz])));
        if !inner.into_iter().all(water) {
            return 0;
        }
        let mut count = 0;
        for ox in -2..=2_i32 {
            for oy in -2..=2_i32 {
                for oz in -2..=2_i32 {
                    let (ax, ay, az) = (ox.abs(), oy.abs(), oz.abs());
                    let outer = ax > 1 || ay > 1 || az > 1;
                    let ring = ox == 0 && (ay == 2 || az == 2)
                        || oy == 0 && (ax == 2 || az == 2)
                        || oz == 0 && (ax == 2 || ay == 2);
                    if outer && ring && is_frame(self.block([x + ox, y + oy, z + oz]).block()) {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    pub fn set_conduit_target(&mut self, pos: Pos, target: Option<u128>) {
        let Some(conduit) = self.conduit_mut(pos) else {
            return;
        };
        if conduit.target != target {
            conduit.target = target;
            self.send_block_updated(pos);
        }
    }
}

fn is_frame(block: Block) -> bool {
    tags()
        .get(BLOCK_TAGS, FRAME_TAG)
        .is_some_and(|blocks| blocks.contains(&u32::from(block.id())))
}
