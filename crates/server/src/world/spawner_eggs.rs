use calcite_nbt::{Compound, Tag};
use calcite_random::RandomSource;

use super::Level;
use super::block_entities::{Data, Spawner, spawn_data};
use super::blocks::Pos;

const ENTITY: &str = "entity";
const ID: &str = "id";
const DATA: &str = "data";
const WEIGHT: &str = "weight";

fn weight(entry: &Tag) -> i32 {
    match entry {
        Tag::Compound(entry) => entry.int(WEIGHT).unwrap_or(0).max(0),
        _ => 0,
    }
}

fn drawn_spawn_data(spawner: &Spawner, random: &mut impl RandomSource) -> Compound {
    let Tag::List(entries) = &spawner.spawn_potentials else {
        return new_spawn_data();
    };
    let total: i32 = entries.iter().map(weight).sum();
    if total <= 0 {
        return new_spawn_data();
    }
    let mut selection = random.next_int_bounded(total);
    for entry in entries {
        selection -= weight(entry);
        if selection < 0 {
            return match entry {
                Tag::Compound(entry) => entry
                    .compound(DATA)
                    .and_then(spawn_data)
                    .unwrap_or_else(new_spawn_data),
                _ => new_spawn_data(),
            };
        }
    }
    new_spawn_data()
}

fn new_spawn_data() -> Compound {
    let mut data = Compound::new();
    data.insert(ENTITY.to_owned(), Tag::Compound(Compound::new()));
    data
}

impl Level {
    pub fn set_spawner_entity(&mut self, pos: Pos, kind: &str, data: Option<&Compound>) -> bool {
        let mut random = self.random.clone();
        let set = self.set_spawner_entity_drawing(pos, kind, data, &mut random);
        self.random = random;
        if set {
            self.send_block_updated(pos);
        }
        set
    }

    pub fn set_spawner_entity_drawing(
        &mut self,
        pos: Pos,
        kind: &str,
        data: Option<&Compound>,
        random: &mut impl RandomSource,
    ) -> bool {
        let Some(Data::Spawner(spawner)) =
            self.block_entity_mut(pos).map(|entity| &mut entity.data)
        else {
            return false;
        };
        let mut next = spawner
            .next_spawn_data
            .take()
            .unwrap_or_else(|| drawn_spawn_data(spawner, random));
        if let Some(Tag::Compound(entity)) = next.get_mut(ENTITY) {
            entity.insert(ID.to_owned(), Tag::String(kind.to_owned()));
            if let Some(data) = data {
                entity.merge(data);
            }
        }
        spawner.next_spawn_data = Some(next);
        self.block_entity_changed(pos);
        true
    }
}
