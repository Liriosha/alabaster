use calcite_ai::brain::keys::{HOME, JOB_SITE, LAST_SLEPT, MEETING_POINT, POTENTIAL_JOB_SITE};
use calcite_ai::brain::{
    GlobalPos, Memory, MemoryKind, MemoryValue, Mind, PositionTracker, SpearStatus,
};
use calcite_java::{block_pos_hash, double_to_string, grown_capacity, hash_map_order_in};
use calcite_protocol::play::{self, DebugBrain};

use crate::game::Game;
use crate::game::component;
use crate::game::entities::{Entity, mob};

const MAX_DESCRIPTION: usize = 255;
const GOLEM_SLEEP_WINDOW: i64 = 24000;
const SET_CAPACITY: usize = 16;
const NO_ANGER: i32 = -1;
const ITEM_REGISTRY: &str = "minecraft:item";
const PROFESSION_REGISTRY: &str = "minecraft:villager_profession";

pub(super) fn has_brain(entity: &Entity) -> bool {
    mob::state(entity)
        .and_then(|mob| mob.thinker.as_ref())
        .is_some_and(|thinker| !thinker.brain.is_brain_dead(&thinker.mind))
}

pub(super) fn brain(game: &Game, level: usize, entity: &Entity) -> Option<Vec<u8>> {
    let mob = mob::state(entity)?;
    let thinker = mob.thinker.as_ref()?;
    let mind = &thinker.mind;
    let time = game.shared.world.levels[level].game_time();
    let names = Names { game, level };
    let villager = mob::villager_of(entity);
    let profession = mob::villager_profession(entity)
        .map_or("", |profession| {
            registered_name(PROFESSION_REGISTRY, profession as u32)
        })
        .to_owned();
    let inventory = mob::carried_items(entity)
        .filter(|items| !items.is_empty())
        .map(|items| {
            let items: Vec<String> = items
                .iter()
                .map(|stack| {
                    format!(
                        "{} {}",
                        stack.count,
                        registered_name(ITEM_REGISTRY, stack.item)
                    )
                })
                .collect();
            format!("[{}]", items.join(", "))
        });
    let mut memories: Vec<String> = mind
        .memories
        .registered()
        .map(|(kind, held)| truncate(&names.memory(kind, held, time)))
        .collect();
    memories.sort();
    let gossips = villager.map_or_else(Vec::new, |villager| {
        let entries = villager.gossips.entries();
        entries
            .into_iter()
            .map(|(target, kind, value)| {
                format!(
                    "{}: {}: {value}",
                    calcite_data::debug_entity_name(target),
                    kind.name.to_uppercase()
                )
            })
            .collect()
    });
    Some(play::debug_brain(&DebugBrain {
        name: entity_name(entity),
        profession,
        xp: villager.map_or(0, |villager| villager.xp),
        health: mob::health(&entity.data),
        max_health: mob.living.max_health(),
        inventory: inventory.unwrap_or_default(),
        wants_golem: villager.is_some() && wants_golem(mind, time),
        anger_level: mob::warden_anger(entity).unwrap_or(NO_ANGER),
        activities: mind
            .active_activities()
            .into_iter()
            .map(|activity| activity.name().to_owned())
            .collect(),
        behaviors: thinker
            .brain
            .running_behaviors()
            .map(|behavior| behavior.debug_string())
            .collect(),
        memories,
        gossips,
        pois: known_positions(mind, &[JOB_SITE, HOME, MEETING_POINT]),
        potential_pois: known_positions(mind, &[POTENTIAL_JOB_SITE]),
    }))
}

fn wants_golem(mind: &Mind, time: i64) -> bool {
    let slept = mind
        .memories
        .get_copy(LAST_SLEPT)
        .is_some_and(|slept| time - slept < GOLEM_SLEEP_WINDOW);
    slept && !mind.memories.has(MemoryKind::GolemDetectedRecently)
}

fn known_positions(mind: &Mind, memories: &[Memory<GlobalPos>]) -> Vec<[i32; 3]> {
    let mut positions: Vec<[i32; 3]> = Vec::new();
    for &memory in memories {
        if let Some(global) = mind.memories.get(memory)
            && !positions.contains(&global.pos)
        {
            positions.push(global.pos);
        }
    }
    let hashes: Vec<i32> = positions.iter().map(|&pos| block_pos_hash(pos)).collect();
    hash_map_order_in(&hashes, grown_capacity(SET_CAPACITY, positions.len()))
        .into_iter()
        .map(|index| positions[index])
        .collect()
}

fn registered_name(registry: &str, id: u32) -> &'static str {
    calcite_data::registry(registry)
        .and_then(|registry| registry.name_of(id as usize))
        .unwrap_or_default()
}

fn truncate(description: &str) -> String {
    let units: Vec<u16> = description.encode_utf16().collect();
    if units.len() <= MAX_DESCRIPTION {
        return description.to_owned();
    }
    format!(
        "{}...",
        String::from_utf16_lossy(&units[..MAX_DESCRIPTION - 3])
    )
}

fn entity_name(entity: &Entity) -> String {
    match &entity.custom_name {
        Some(name) => calcite_protocol::plain_text(&component::encode(name)),
        None => calcite_data::debug_entity_name(entity.uuid),
    }
}

fn block_pos(pos: [i32; 3]) -> String {
    format!("BlockPos{{x={}, y={}, z={}}}", pos[0], pos[1], pos[2])
}

fn spear_status(status: SpearStatus) -> &'static str {
    match status {
        SpearStatus::Approach => "APPROACH",
        SpearStatus::Charging => "CHARGING",
        SpearStatus::Retreat => "RETREAT",
    }
}

fn listed(names: impl Iterator<Item = String>) -> String {
    format!("[{}]", names.collect::<Vec<_>>().join(", "))
}

struct Names<'a> {
    game: &'a Game,
    level: usize,
}

impl Names<'_> {
    fn of_id(&self, id: i32) -> String {
        let store = &self.game.entities[self.level];
        if let Some(connection) = store.player_connection(id)
            && let Some(player) = self.game.player(connection)
        {
            return player.profile.name.clone();
        }
        store.get(id).map_or_else(|| "-".to_owned(), entity_name)
    }

    fn of_uuid(&self, uuid: u128) -> String {
        let player = self
            .game
            .in_game()
            .find(|(_, player)| player.profile.id == uuid && player.level_index() == self.level);
        if let Some((_, player)) = player {
            return player.profile.name.clone();
        }
        self.game.entities[self.level]
            .entity_with_uuid(uuid)
            .map_or_else(|| "-".to_owned(), |id| self.of_id(id))
    }

    fn of_tracker(&self, tracker: &PositionTracker) -> String {
        match *tracker {
            PositionTracker::Block(pos) => block_pos(pos),
            PositionTracker::Point(point) => block_pos(point.map(|axis| axis.floor() as i32)),
            PositionTracker::Entity { id, .. } => self.of_id(id),
        }
    }

    fn value(&self, value: &MemoryValue) -> String {
        match value {
            MemoryValue::Unit => "INSTANCE".to_owned(),
            MemoryValue::Bool(flag) => flag.to_string(),
            MemoryValue::Int(number) => number.to_string(),
            MemoryValue::Long(number) => number.to_string(),
            MemoryValue::Block(pos) => block_pos(*pos),
            MemoryValue::Point(point) => format!(
                "({}, {}, {})",
                double_to_string(point[0]),
                double_to_string(point[1]),
                double_to_string(point[2])
            ),
            MemoryValue::Global(global) => block_pos(global.pos),
            MemoryValue::Globals(globals) => {
                listed(globals.0.iter().map(|global| block_pos(global.pos)))
            }
            MemoryValue::Entity(entity) => self.of_id(entity.0),
            MemoryValue::Entities(entities) => listed(entities.0.iter().map(|&id| self.of_id(id))),
            MemoryValue::Uuid(uuid) => self.of_uuid(*uuid),
            MemoryValue::Uuids(uuids) => listed(uuids.0.iter().map(|&uuid| self.of_uuid(uuid))),
            MemoryValue::Walk(walk) => self.of_tracker(&walk.target),
            MemoryValue::Look(tracker) => self.of_tracker(tracker),
            MemoryValue::Hurt(hurt) => match hurt.attacker {
                Some(attacker) => self.of_id(attacker),
                None => {
                    let message = calcite_data::damage_types()
                        .get(hurt.damage_type as usize)
                        .map_or("generic", |kind| kind.message_id);
                    format!("DamageSource ({message})")
                }
            },
            MemoryValue::Visible(visible) => {
                listed(visible.nearby.iter().map(|&id| self.of_id(id)))
            }
            MemoryValue::Spear(status) => spear_status(*status).to_owned(),
        }
    }

    fn memory(
        &self,
        kind: MemoryKind,
        held: Option<(&MemoryValue, Option<i64>)>,
        time: i64,
    ) -> String {
        let description = match held {
            None => "-".to_owned(),
            Some((MemoryValue::Long(heard), _)) if kind == MemoryKind::HeardBellTime => {
                format!("{} ticks ago", time - heard)
            }
            Some((value, Some(_))) => format!("{} (ttl: {time})", self.value(value)),
            Some((value, None)) => self.value(value),
        };
        format!("{}: {description}", kind.name())
    }
}
