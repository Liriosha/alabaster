use std::cmp::Ordering;

use calcite_java::{OpenHashMap, UuidKey};
use calcite_nbt::{Compound, Tag};

use super::super::collections_random::thread_random_between_inclusive;
use super::super::combat::uuid_of;

const SUSPECTS: &str = "suspects";
const UUID: &str = "uuid";
const ANGER: &str = "anger";
const CONVERSION_DELAY: i32 = 2;
const MAX_ANGER: i32 = 150;
const LOAD_FACTOR: f32 = 0.75;
const AGITATED_ANGER: i32 = 40;
pub const ANGRY_ANGER: i32 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AngerLevel {
    Calm,
    Agitated,
    Angry,
}

impl AngerLevel {
    pub fn of(anger: i32) -> AngerLevel {
        if anger >= ANGRY_ANGER {
            AngerLevel::Angry
        } else if anger >= AGITATED_ANGER {
            AngerLevel::Agitated
        } else {
            AngerLevel::Calm
        }
    }

    pub fn angry(self) -> bool {
        self == AngerLevel::Angry
    }

    pub fn ambient_sound(self) -> &'static str {
        match self {
            AngerLevel::Calm => "minecraft:entity.warden.ambient",
            AngerLevel::Agitated => "minecraft:entity.warden.agitated",
            AngerLevel::Angry => "minecraft:entity.warden.angry",
        }
    }

    pub fn listening_sound(self) -> &'static str {
        match self {
            AngerLevel::Calm => "minecraft:entity.warden.listening",
            AngerLevel::Agitated | AngerLevel::Angry => "minecraft:entity.warden.listening_angry",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suspect {
    pub id: i32,
    pub uuid: u128,
    pub player: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Valid,
    Invalid,
    Unloaded,
    Gone,
}

pub trait Witness {
    fn standing(&self, suspect: &Suspect) -> Standing;

    fn find(&self, uuid: u128) -> Option<Suspect>;
}

#[derive(Clone, Debug)]
pub struct AngerManagement {
    conversion_delay: i32,
    highest_anger: i32,
    suspects: Vec<(Suspect, i32)>,
    anger_by_uuid: OpenHashMap<UuidKey, i32>,
}

impl Default for AngerManagement {
    fn default() -> AngerManagement {
        AngerManagement::new(Vec::new())
    }
}

fn compare(
    &(first, first_anger): &(Suspect, i32),
    &(second, second_anger): &(Suspect, i32),
) -> Ordering {
    if first == second {
        return Ordering::Equal;
    }
    let (first_angry, second_angry) = (
        AngerLevel::of(first_anger).angry(),
        AngerLevel::of(second_anger).angry(),
    );
    if first_angry != second_angry {
        return if first_angry {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if first.player != second.player {
        return if first.player {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    second_anger.cmp(&first_anger)
}

fn saved_pair(tag: &Tag) -> Option<(u128, i32)> {
    let Tag::Compound(pair) = tag else {
        return None;
    };
    let uuid = uuid_of(pair.get(UUID))?;
    let anger = pair
        .get(ANGER)
        .and_then(Tag::int_value)
        .filter(|anger| *anger >= 0)?;
    Some((uuid, anger))
}

fn pair_tag(uuid: u128, anger: i32) -> Tag {
    let mut pair = Compound::new();
    pair.insert(UUID.to_owned(), Tag::from_uuid(uuid));
    pair.insert(ANGER.to_owned(), Tag::Int(anger));
    Tag::Compound(pair)
}

impl AngerManagement {
    fn new(saved: Vec<(u128, i32)>) -> AngerManagement {
        let mut anger_by_uuid = OpenHashMap::with_expected(saved.len(), LOAD_FACTOR);
        for (uuid, anger) in saved {
            anger_by_uuid.insert(UuidKey(uuid), anger);
        }
        AngerManagement {
            conversion_delay: if calcite_random::seeded_entities() {
                0
            } else {
                thread_random_between_inclusive(0, CONVERSION_DELAY)
            },
            highest_anger: 0,
            suspects: Vec::new(),
            anger_by_uuid,
        }
    }

    pub fn load(tag: Option<&Tag>) -> AngerManagement {
        let Some(Tag::Compound(tag)) = tag else {
            return AngerManagement::default();
        };
        let saved = match tag.get(SUSPECTS) {
            Some(Tag::List(pairs)) => pairs
                .iter()
                .map(saved_pair)
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        AngerManagement::new(saved)
    }

    pub fn save(&self) -> Tag {
        let pairs: Vec<Tag> = self
            .suspects
            .iter()
            .map(|&(suspect, anger)| pair_tag(suspect.uuid, anger))
            .chain(
                self.anger_by_uuid
                    .stream()
                    .map(|(&UuidKey(uuid), &anger)| pair_tag(uuid, anger)),
            )
            .collect();
        let mut tag = Compound::new();
        if !pairs.is_empty() {
            tag.insert(SUSPECTS.to_owned(), Tag::List(pairs));
        }
        Tag::Compound(tag)
    }

    pub fn tick(&mut self, witness: &impl Witness) {
        self.conversion_delay -= 1;
        if self.conversion_delay <= 0 {
            self.convert_from_uuids(witness);
            self.conversion_delay = CONVERSION_DELAY;
        }
        let saved: Vec<(UuidKey, i32)> = self
            .anger_by_uuid
            .iter()
            .map(|(&uuid, &anger)| (uuid, anger))
            .collect();
        for (uuid, anger) in saved {
            if anger <= 1 {
                self.anger_by_uuid.remove(&uuid);
            } else {
                self.anger_by_uuid.insert(uuid, anger - 1);
            }
        }
        let suspects = std::mem::take(&mut self.suspects);
        for (suspect, anger) in suspects {
            let standing = witness.standing(&suspect);
            if anger > 1 && standing == Standing::Valid {
                self.suspects.push((suspect, anger - 1));
            } else if anger > 1 && standing == Standing::Unloaded {
                self.anger_by_uuid.insert(UuidKey(suspect.uuid), anger - 1);
            }
        }
        self.sort_and_update_highest_anger();
    }

    fn convert_from_uuids(&mut self, witness: &impl Witness) {
        let saved: Vec<(UuidKey, i32)> = self
            .anger_by_uuid
            .iter()
            .map(|(&uuid, &anger)| (uuid, anger))
            .collect();
        for (uuid, anger) in saved {
            if let Some(suspect) = witness.find(uuid.0) {
                self.suspects.push((suspect, anger));
                self.anger_by_uuid.remove(&uuid);
            }
        }
    }

    fn sort_and_update_highest_anger(&mut self) {
        self.suspects.sort_by(compare);
        self.highest_anger = self
            .suspects
            .iter()
            .map(|&(_, anger)| anger)
            .max()
            .unwrap_or(0);
    }

    pub fn increase(&mut self, suspect: Suspect, increment: i32) -> i32 {
        let anger = match self
            .suspects
            .iter_mut()
            .find(|(known, _)| known.id == suspect.id)
        {
            Some((_, anger)) => {
                *anger = MAX_ANGER.min(*anger + increment);
                *anger
            }
            None => {
                let anger = MAX_ANGER.min(increment)
                    + self
                        .anger_by_uuid
                        .remove(&UuidKey(suspect.uuid))
                        .unwrap_or(0);
                self.suspects.push((suspect, anger));
                anger
            }
        };
        self.sort_and_update_highest_anger();
        anger
    }

    pub fn clear(&mut self, id: i32) {
        self.suspects.retain(|(suspect, _)| suspect.id != id);
        self.sort_and_update_highest_anger();
    }

    pub fn active_anger(&self, target: Option<i32>) -> i32 {
        match target {
            None => self.highest_anger,
            Some(id) => self
                .suspects
                .iter()
                .find(|(suspect, _)| suspect.id == id)
                .map_or(0, |&(_, anger)| anger),
        }
    }

    pub fn active_entity(&self, can_target: impl Fn(i32) -> bool) -> Option<i32> {
        self.suspects
            .iter()
            .map(|(suspect, _)| suspect.id)
            .find(|&id| can_target(id))
    }
}
