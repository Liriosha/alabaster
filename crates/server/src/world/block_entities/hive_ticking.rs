use calcite_data::{BlockState, Direction, EnvValue, env_ids};
use calcite_nbt::{Compound, Tag};
use calcite_physics::{CollisionContext, collision_shape};
use calcite_random::RandomSource;

use super::{Data, Pos};
use crate::physics::LoadedLevel;
use crate::world::Level;
use crate::world::blocks::sound_event;
use crate::world::interaction::{Effect, value};

const TICKS_IN_HIVE: &str = "ticks_in_hive";
const MIN_TICKS_IN_HIVE: &str = "min_ticks_in_hive";
const ENTITY_DATA: &str = "entity_data";
const HAS_NECTAR: &str = "HasNectar";
const FACING: &str = "facing";
const WORK_SOUND: &str = "minecraft:block.beehive.work";
const WORK_CHANCE: f64 = 0.005;

static EMPTY_CONTEXT: CollisionContext = CollisionContext::Empty { fluids: false };

pub struct Release {
    pub index: usize,
    pub entity_data: Compound,
    pub ticks_in_hive: i32,
    pub honey_delivered: bool,
    pub occupant: Tag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseStatus {
    Ticked,
    Released,
    Emergency,
}

pub struct HiveRelease {
    pub pos: Pos,
    pub state: BlockState,
    pub facing: [i32; 3],
    pub front_blocked: bool,
    pub flower: Option<Pos>,
    pub releases: Vec<Release>,
    pub status: ReleaseStatus,
    pub player: Option<u128>,
    pub sedated: bool,
}

fn int(bee: &Compound, key: &str) -> i32 {
    bee.get(key).and_then(Tag::int_value).unwrap_or(0)
}

fn tick_occupant(bee: &mut Tag) -> Option<(Compound, i32)> {
    let Tag::Compound(bee) = bee else {
        return None;
    };
    let ticks = int(bee, TICKS_IN_HIVE);
    bee.insert(TICKS_IN_HIVE.to_owned(), Tag::Int(ticks.wrapping_add(1)));
    if ticks <= int(bee, MIN_TICKS_IN_HIVE) {
        return None;
    }
    Some((
        bee.compound(ENTITY_DATA).cloned().unwrap_or_default(),
        ticks + 1,
    ))
}

impl Level {
    pub(in crate::world) fn tick_beehive(&mut self, pos: Pos) -> Option<HiveRelease> {
        let state = self.block(pos);
        let Some(Data::Beehive(hive)) = self.block_entity_mut(pos).map(|entity| &mut entity.data)
        else {
            return None;
        };
        let flower = hive.flower_pos;
        let releases: Vec<Release> = hive
            .bees
            .iter_mut()
            .enumerate()
            .filter_map(|(index, bee)| {
                let (entity_data, ticks_in_hive) = tick_occupant(bee)?;
                let honey_delivered = entity_data.boolean(HAS_NECTAR).unwrap_or(false);
                Some(Release {
                    index,
                    entity_data,
                    ticks_in_hive,
                    honey_delivered,
                    occupant: bee.clone(),
                })
            })
            .collect();
        let (facing, front_blocked) = self.hive_front(pos, state);
        if releases.is_empty() || self.bees_stay(pos) || front_blocked {
            self.hive_work(pos);
            return None;
        }
        Some(HiveRelease {
            pos,
            state,
            facing,
            front_blocked,
            flower,
            releases,
            status: ReleaseStatus::Ticked,
            player: None,
            sedated: false,
        })
    }

    fn hive_front(&self, pos: Pos, state: BlockState) -> ([i32; 3], bool) {
        let facing = value(state, FACING)
            .and_then(Direction::from_name)
            .map_or([0, 0, 0], Direction::offset);
        let front = [pos[0] + facing[0], pos[1] + facing[1], pos[2] + facing[2]];
        (
            facing,
            !collision_shape(self.block(front), &LoadedLevel(self), front, &EMPTY_CONTEXT)
                .is_empty(),
        )
    }

    fn bees_stay(&self, pos: Pos) -> bool {
        matches!(
            self.block_attribute(env_ids::BEES_STAY_IN_HIVE, pos),
            EnvValue::Bool(true)
        )
    }

    pub fn hive_release(
        &self,
        pos: Pos,
        state: BlockState,
        status: ReleaseStatus,
        player: Option<u128>,
    ) -> Option<HiveRelease> {
        let Some(Data::Beehive(hive)) = self.block_entity(pos).map(|entity| &entity.data) else {
            return None;
        };
        let (facing, front_blocked) = self.hive_front(pos, state);
        if status != ReleaseStatus::Emergency && (front_blocked || self.bees_stay(pos)) {
            return None;
        }
        let releases: Vec<Release> = hive
            .bees
            .iter()
            .enumerate()
            .filter_map(|(index, bee)| {
                let entity_data = super::beehive::inhabitor(bee)?.clone();
                let ticks_in_hive = match bee {
                    Tag::Compound(bee) => int(bee, TICKS_IN_HIVE),
                    _ => 0,
                };
                Some(Release {
                    index,
                    entity_data,
                    ticks_in_hive,
                    honey_delivered: false,
                    occupant: bee.clone(),
                })
            })
            .collect();
        if releases.is_empty() {
            return None;
        }
        let sedated = player.is_some() && self.is_smokey(pos);
        Some(HiveRelease {
            pos,
            state,
            facing,
            front_blocked,
            flower: hive.flower_pos,
            releases,
            status,
            player,
            sedated,
        })
    }

    pub(in crate::world) fn release_hive(
        &mut self,
        pos: Pos,
        state: BlockState,
        status: ReleaseStatus,
        player: Option<u128>,
    ) {
        let Some(release) = self.hive_release(pos, state, status, player) else {
            return;
        };
        self.remove_occupants(pos, release.releases.iter().map(|bee| bee.index).collect());
        self.queue_effect(Effect::ReleaseHive(Box::new(release)));
    }

    fn remove_occupants(&mut self, pos: Pos, mut released: Vec<usize>) {
        released.sort_unstable();
        if let Some(Data::Beehive(hive)) = self.block_entity_mut(pos).map(|entity| &mut entity.data)
        {
            for index in released.iter().rev() {
                hive.bees.remove(*index);
            }
        }
        if !released.is_empty() {
            self.mark_block_entity_changed(pos);
        }
    }

    pub fn restore_hive_occupants(
        &mut self,
        pos: Pos,
        taken: &[usize],
        mut failed: Vec<(usize, Tag)>,
    ) {
        if failed.is_empty() {
            return;
        }
        failed.sort_unstable_by_key(|(index, _)| *index);
        let kept: Vec<usize> = failed.iter().map(|(index, _)| *index).collect();
        if let Some(Data::Beehive(hive)) = self.block_entity_mut(pos).map(|entity| &mut entity.data)
        {
            for (index, bee) in failed {
                let gone_before = taken
                    .iter()
                    .filter(|&&other| other < index && !kept.contains(&other))
                    .count();
                let at = (index - gone_before).min(hive.bees.len());
                hive.bees.insert(at, bee);
            }
        }
    }

    pub fn finish_hive_release(&mut self, pos: Pos, released: Vec<usize>) {
        self.remove_occupants(pos, released);
        self.hive_work(pos);
    }

    fn hive_work(&mut self, pos: Pos) {
        let occupied = matches!(self.block_entity(pos).map(|entity| &entity.data), Some(Data::Beehive(hive)) if !hive.bees.is_empty());
        if occupied && self.random.next_double() < WORK_CHANCE {
            let position = [
                f64::from(pos[0]) + 0.5,
                f64::from(pos[1]),
                f64::from(pos[2]) + 0.5,
            ];
            self.play_sound_at(sound_event(WORK_SOUND), position, 1.0, 1.0, false);
        }
    }
}
