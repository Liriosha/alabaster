use calcite_data::identifier;
use calcite_nbt::{Compound, Tag};

use super::int_or;
use super::spawn_equipment::EquipmentTable;
use super::spawn_rules::LightLimits;

const DELAY: &str = "Delay";
const MIN_SPAWN_DELAY: &str = "MinSpawnDelay";
const MAX_SPAWN_DELAY: &str = "MaxSpawnDelay";
const SPAWN_COUNT: &str = "SpawnCount";
const MAX_NEARBY_ENTITIES: &str = "MaxNearbyEntities";
const REQUIRED_PLAYER_RANGE: &str = "RequiredPlayerRange";
const SPAWN_RANGE: &str = "SpawnRange";
pub const SPAWN_DATA: &str = "SpawnData";
pub const SPAWN_POTENTIALS: &str = "SpawnPotentials";
const ENTITY: &str = "entity";
const CUSTOM_SPAWN_RULES: &str = "custom_spawn_rules";
const EQUIPMENT: &str = "equipment";
const ID: &str = "id";
const DATA: &str = "data";
const WEIGHT: &str = "weight";

#[derive(Clone, Debug, PartialEq)]
pub struct Spawner {
    pub delay: i32,
    pub min_spawn_delay: i32,
    pub max_spawn_delay: i32,
    pub spawn_count: i32,
    pub max_nearby_entities: i32,
    pub required_player_range: i32,
    pub spawn_range: i32,
    pub next_spawn_data: Option<Compound>,
    pub spawn_potentials: Tag,
}

impl Default for Spawner {
    fn default() -> Spawner {
        Spawner {
            delay: 20,
            min_spawn_delay: 200,
            max_spawn_delay: 800,
            spawn_count: 4,
            max_nearby_entities: 6,
            required_player_range: 16,
            spawn_range: 4,
            next_spawn_data: None,
            spawn_potentials: Tag::List(Vec::new()),
        }
    }
}

impl Spawner {
    pub fn load(&self, tag: &Compound) -> Spawner {
        let next_spawn_data = tag
            .compound(SPAWN_DATA)
            .and_then(spawn_data)
            .or_else(|| self.next_spawn_data.clone());
        let spawn_potentials = match tag.get(SPAWN_POTENTIALS) {
            Some(potentials @ Tag::List(_)) => potentials.clone(),
            _ => Tag::List(vec![weighted(
                next_spawn_data.clone().unwrap_or_else(new_spawn_data),
            )]),
        };
        Spawner {
            delay: tag
                .get(DELAY)
                .and_then(Tag::int_value)
                .map_or(20, |delay| i32::from(delay as i16)),
            min_spawn_delay: int_or(tag, MIN_SPAWN_DELAY, 200),
            max_spawn_delay: int_or(tag, MAX_SPAWN_DELAY, 800),
            spawn_count: int_or(tag, SPAWN_COUNT, 4),
            max_nearby_entities: int_or(tag, MAX_NEARBY_ENTITIES, 6),
            required_player_range: int_or(tag, REQUIRED_PLAYER_RANGE, 16),
            spawn_range: int_or(tag, SPAWN_RANGE, 4),
            next_spawn_data,
            spawn_potentials,
        }
    }

    pub fn generated(entity: Option<&str>) -> Spawner {
        let next_spawn_data = entity.map(|id| {
            let mut data = new_spawn_data();
            if let Some(Tag::Compound(entity)) = data.get_mut(ENTITY) {
                entity.insert(ID.to_owned(), Tag::String(id.to_owned()));
            }
            data
        });
        Spawner {
            next_spawn_data,
            ..Spawner::default()
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(DELAY.to_owned(), Tag::Short(self.delay as i16));
        for (key, value) in [
            (MIN_SPAWN_DELAY, self.min_spawn_delay),
            (MAX_SPAWN_DELAY, self.max_spawn_delay),
            (SPAWN_COUNT, self.spawn_count),
            (MAX_NEARBY_ENTITIES, self.max_nearby_entities),
            (REQUIRED_PLAYER_RANGE, self.required_player_range),
            (SPAWN_RANGE, self.spawn_range),
        ] {
            tag.insert(key.to_owned(), Tag::Short(value as i16));
        }
        if let Some(data) = &self.next_spawn_data {
            tag.insert(SPAWN_DATA.to_owned(), Tag::Compound(data.clone()));
        }
        tag.insert(SPAWN_POTENTIALS.to_owned(), self.spawn_potentials.clone());
    }

    pub fn update_tag(&self) -> Compound {
        let mut tag = Compound::new();
        self.save(&mut tag);
        tag.remove(SPAWN_POTENTIALS);
        tag.into_java_order()
    }
}

pub fn spawn_data(saved: &Compound) -> Option<Compound> {
    let mut entity = saved.compound(ENTITY)?.clone();
    match entity.string(ID).and_then(identifier::parse) {
        Some(id) => {
            entity.insert(ID.to_owned(), Tag::String(id));
        }
        None => {
            entity.remove(ID);
        }
    }
    let mut data = Compound::new();
    data.insert(ENTITY.to_owned(), Tag::Compound(entity));
    if let Some(limits) = saved
        .get(CUSTOM_SPAWN_RULES)
        .and_then(|rules| LightLimits::decode(rules).0)
    {
        data.insert(CUSTOM_SPAWN_RULES.to_owned(), Tag::Compound(limits.write()));
    }
    if let Some(equipment) = saved.compound(EQUIPMENT).and_then(EquipmentTable::read) {
        data.insert(EQUIPMENT.to_owned(), Tag::Compound(equipment.write()));
    }
    Some(data)
}

fn new_spawn_data() -> Compound {
    let mut data = Compound::new();
    data.insert(ENTITY.to_owned(), Tag::Compound(Compound::new()));
    data
}

fn weighted(data: Compound) -> Tag {
    let mut entry = Compound::new();
    entry.insert(DATA.to_owned(), Tag::Compound(data));
    entry.insert(WEIGHT.to_owned(), Tag::Int(1));
    Tag::Compound(entry)
}
