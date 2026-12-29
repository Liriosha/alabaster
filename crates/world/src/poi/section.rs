use calcite_data::{identifier, poi_types};
use calcite_java::{JavaHash, JavaHashSet, OpenHashMap, block_pos_hash};
use calcite_nbt::{Compound, Tag};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoiRecord {
    pub pos: [i32; 3],
    pub kind: u16,
    pub free_tickets: i32,
}

impl PoiRecord {
    pub fn new(pos: [i32; 3], kind: u16) -> PoiRecord {
        PoiRecord {
            pos,
            kind,
            free_tickets: max_tickets(kind),
        }
    }

    pub fn has_space(&self) -> bool {
        self.free_tickets > 0
    }

    pub fn is_occupied(&self) -> bool {
        self.free_tickets != max_tickets(self.kind)
    }

    fn acquire_ticket(&mut self) -> bool {
        if self.free_tickets <= 0 {
            return false;
        }
        self.free_tickets -= 1;
        true
    }

    fn release_ticket(&mut self) -> bool {
        if self.free_tickets >= max_tickets(self.kind) {
            return false;
        }
        self.free_tickets += 1;
        true
    }
}

fn max_tickets(kind: u16) -> i32 {
    poi_types()[usize::from(kind)].max_tickets
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupancy {
    HasSpace,
    IsOccupied,
    Any,
}

impl Occupancy {
    pub fn test(self, record: &PoiRecord) -> bool {
        match self {
            Occupancy::HasSpace => record.has_space(),
            Occupancy::IsOccupied => record.is_occupied(),
            Occupancy::Any => true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Member {
    pos: [i32; 3],
    slot: usize,
}

impl PartialEq for Member {
    fn eq(&self, other: &Member) -> bool {
        self.pos == other.pos
    }
}

impl Eq for Member {}

impl JavaHash for Member {
    fn java_hash(&self) -> i32 {
        block_pos_hash(self.pos)
    }
}

fn local_key([x, y, z]: [i32; 3]) -> i32 {
    (x & 15) << 8 | (z & 15) << 4 | (y & 15)
}

#[derive(Clone, Debug, Default)]
pub struct PoiSection {
    valid: bool,
    slots: Vec<PoiRecord>,
    records: OpenHashMap<i32, usize>,
    by_type: Vec<(u16, JavaHashSet<Member>)>,
}

pub enum Added {
    New,
    Present,
}

impl PoiSection {
    pub fn new() -> PoiSection {
        PoiSection {
            valid: true,
            ..PoiSection::default()
        }
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn add(&mut self, pos: [i32; 3], kind: u16) -> Added {
        self.insert(PoiRecord::new(pos, kind))
    }

    fn insert(&mut self, record: PoiRecord) -> Added {
        let key = local_key(record.pos);
        if let Some(&slot) = self.records.get(&key)
            && self.slots[slot].kind == record.kind
        {
            return Added::Present;
        }
        let slot = self.slots.len();
        self.slots.push(record);
        self.records.insert(key, slot);
        let members = match self
            .by_type
            .iter()
            .position(|(kind, _)| *kind == record.kind)
        {
            Some(index) => &mut self.by_type[index].1,
            None => {
                self.by_type.push((record.kind, JavaHashSet::default()));
                &mut self.by_type.last_mut().expect("just pushed").1
            }
        };
        members.insert(Member {
            pos: record.pos,
            slot,
        });
        Added::New
    }

    pub fn remove(&mut self, pos: [i32; 3]) -> bool {
        let Some(slot) = self.records.remove(&local_key(pos)) else {
            return false;
        };
        let record = self.slots[slot];
        if let Some((_, members)) = self
            .by_type
            .iter_mut()
            .find(|(kind, _)| *kind == record.kind)
        {
            members.remove(&Member {
                pos: record.pos,
                slot,
            });
        }
        true
    }

    pub fn record(&self, pos: [i32; 3]) -> Option<&PoiRecord> {
        self.records
            .get(&local_key(pos))
            .map(|&slot| &self.slots[slot])
    }

    pub fn release(&mut self, pos: [i32; 3]) -> Option<bool> {
        let slot = *self.records.get(&local_key(pos))?;
        Some(self.slots[slot].release_ticket())
    }

    pub fn acquire(&mut self, slot: usize) -> bool {
        self.slots[slot].acquire_ticket()
    }

    pub fn records(
        &self,
        predicate: &impl Fn(u16) -> bool,
        occupancy: Occupancy,
    ) -> Vec<(usize, PoiRecord)> {
        let mut kinds: Vec<&(u16, JavaHashSet<Member>)> = self
            .by_type
            .iter()
            .filter(|(kind, _)| predicate(*kind))
            .collect();
        kinds.sort_by_key(|(kind, _)| *kind);
        kinds
            .into_iter()
            .flat_map(|(_, members)| members.iter())
            .map(|member| (member.slot, self.slots[member.slot]))
            .filter(|(_, record)| occupancy.test(record))
            .collect()
    }

    pub fn refresh(&mut self, found: Vec<([i32; 3], u16)>) {
        if self.valid {
            return;
        }
        let old: Vec<(i32, PoiRecord)> = self
            .records
            .iter()
            .map(|(&key, &slot)| (key, self.slots[slot]))
            .collect();
        self.slots.clear();
        self.records = OpenHashMap::default();
        self.by_type.clear();
        for (pos, kind) in found {
            let key = local_key(pos);
            let record = old
                .iter()
                .find(|(held, _)| *held == key)
                .map_or(PoiRecord::new(pos, kind), |(_, record)| *record);
            self.insert(record);
        }
        self.valid = true;
    }

    pub fn pack(&self) -> Compound {
        let mut section = Compound::new();
        if self.valid {
            section.insert("Valid".to_owned(), Tag::Byte(1));
        }
        let records = self
            .records
            .stream()
            .map(|(_, &slot)| {
                let record = self.slots[slot];
                let mut tag = Compound::new();
                tag.insert("pos".to_owned(), Tag::IntArray(record.pos.to_vec()));
                tag.insert(
                    "type".to_owned(),
                    Tag::String(poi_types()[usize::from(record.kind)].name.to_owned()),
                );
                if record.free_tickets != 0 {
                    tag.insert("free_tickets".to_owned(), Tag::Int(record.free_tickets));
                }
                Tag::Compound(tag)
            })
            .collect();
        section.insert("Records".to_owned(), Tag::List(records));
        section
    }

    pub fn unpack(tag: &Compound) -> Option<PoiSection> {
        let records = tag.list("Records")?;
        let mut section = PoiSection {
            valid: tag
                .get("Valid")
                .and_then(Tag::byte_value)
                .is_some_and(|valid| valid != 0),
            ..PoiSection::default()
        };
        for record in records {
            if let Tag::Compound(record) = record
                && let Some(record) = unpack_record(record)
            {
                section.insert(record);
            }
        }
        Some(section)
    }
}

fn unpack_record(tag: &Compound) -> Option<PoiRecord> {
    let pos: [i32; 3] = tag.int_array("pos")?.try_into().ok()?;
    let name = identifier::parse(tag.string("type")?)?;
    let kind = poi_types().iter().position(|kind| kind.name == name)?;
    let free_tickets = match tag.get("free_tickets") {
        None => 0,
        Some(tickets) => tickets.int_value()?,
    };
    Some(PoiRecord {
        pos,
        kind: kind as u16,
        free_tickets,
    })
}
