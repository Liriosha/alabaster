use std::io;
use std::path::Path;

use calcite_codec::{
    DataResult, Fields, boolean, enum_name, field, fixed_ints, float, int, list, long, map,
    optional_field, uuid,
};
use calcite_nbt::{Compound, Tag};
use calcite_world::{Parsed, write_saved_data};

use super::Raids;
use super::raid::{Hero, Raid, STATUSES};

pub const RAIDS_FILE: &str = "raids";
const RAIDS: &str = "raids";
const NEXT_ID: &str = "next_id";
const TICK: &str = "tick";
const ID: &str = "id";
const STARTED: &str = "started";
const ACTIVE: &str = "active";
const TICKS_ACTIVE: &str = "ticks_active";
const OMEN_LEVEL: &str = "raid_omen_level";
const GROUPS_SPAWNED: &str = "groups_spawned";
const COOLDOWN_TICKS: &str = "cooldown_ticks";
const POST_RAID_TICKS: &str = "post_raid_ticks";
const TOTAL_HEALTH: &str = "total_health";
const GROUP_COUNT: &str = "group_count";
const STATUS: &str = "status";
const CENTER: &str = "center";
const HEROES: &str = "heroes_of_the_village";

impl Raids {
    pub fn load(saved: Option<&Compound>) -> Parsed<Raids> {
        let Some(saved) = saved else {
            return Parsed {
                value: Raids::default(),
                problem: None,
            };
        };
        let mut fields = Fields::new();
        let raids = fields.take(optional_field(saved, RAIDS, |raids| list(raids, unpack)));
        let next_id = fields.take(field(saved, NEXT_ID, int));
        let tick = fields.take(field(saved, TICK, int));
        let decoded = fields.finish(|| {
            let mut loaded = Raids {
                next_id: next_id?,
                tick: tick?,
                dirty: false,
                ..Raids::default()
            };
            for (id, raid) in raids?.unwrap_or_default() {
                loaded.raids.insert(id, raid);
            }
            Some(loaded)
        });
        Parsed::of(decoded, Raids::default)
    }

    pub fn save_if_dirty(&mut self, folder: &Path) -> io::Result<()> {
        if !std::mem::take(&mut self.dirty) {
            return Ok(());
        }
        let mut data = Compound::new();
        let packed: Vec<Tag> = self
            .raids
            .iter()
            .map(|(id, raid)| Tag::Compound(pack(*id, raid)))
            .collect();
        if !packed.is_empty() {
            data.insert(RAIDS.to_owned(), Tag::List(packed));
        }
        data.insert(NEXT_ID.to_owned(), Tag::Int(self.next_id));
        data.insert(TICK.to_owned(), Tag::Int(self.tick));
        write_saved_data(folder, RAIDS_FILE, data)
    }
}

fn unpack(tag: &Tag) -> DataResult<'_, (i32, Raid)> {
    map(tag).flat_map(|packed| {
        let mut fields = Fields::new();
        let id = fields.take(field(packed, ID, int));
        let started = fields.take(field(packed, STARTED, boolean));
        let active = fields.take(field(packed, ACTIVE, boolean));
        let ticks_active = fields.take(field(packed, TICKS_ACTIVE, long));
        let omen_level = fields.take(field(packed, OMEN_LEVEL, int));
        let groups_spawned = fields.take(field(packed, GROUPS_SPAWNED, int));
        let cooldown_ticks = fields.take(field(packed, COOLDOWN_TICKS, int));
        let post_raid_ticks = fields.take(field(packed, POST_RAID_TICKS, int));
        let total_health = fields.take(field(packed, TOTAL_HEALTH, float));
        let group_count = fields.take(field(packed, GROUP_COUNT, int));
        let status = fields.take(field(packed, STATUS, |status| {
            enum_name(status, &STATUSES.map(|(_, name)| name))
        }));
        let center = fields.take(field(packed, CENTER, fixed_ints::<3>));
        let heroes = fields.take(field(packed, HEROES, |heroes| list(heroes, uuid)));
        fields.finish(|| {
            let mut raid = Raid::loaded(center?, group_count?);
            raid.started = started?;
            raid.active = active?;
            raid.ticks_active = ticks_active?;
            raid.omen_level = omen_level?;
            raid.groups_spawned = groups_spawned?;
            raid.cooldown_ticks = cooldown_ticks?;
            raid.post_raid_ticks = post_raid_ticks?;
            raid.total_health = total_health?;
            raid.status = STATUSES[status?].0;
            for hero in heroes? {
                raid.heroes.insert(Hero(hero));
            }
            Some((id?, raid))
        })
    })
}

fn pack(id: i32, raid: &Raid) -> Compound {
    let mut packed = Compound::new();
    packed.insert(ID.to_owned(), Tag::Int(id));
    packed.insert(STARTED.to_owned(), Tag::Byte(i8::from(raid.started)));
    packed.insert(ACTIVE.to_owned(), Tag::Byte(i8::from(raid.active)));
    packed.insert(TICKS_ACTIVE.to_owned(), Tag::Long(raid.ticks_active));
    packed.insert(OMEN_LEVEL.to_owned(), Tag::Int(raid.omen_level));
    packed.insert(GROUPS_SPAWNED.to_owned(), Tag::Int(raid.groups_spawned));
    packed.insert(COOLDOWN_TICKS.to_owned(), Tag::Int(raid.cooldown_ticks));
    packed.insert(POST_RAID_TICKS.to_owned(), Tag::Int(raid.post_raid_ticks));
    packed.insert(TOTAL_HEALTH.to_owned(), Tag::Float(raid.total_health));
    packed.insert(GROUP_COUNT.to_owned(), Tag::Int(raid.num_groups));
    packed.insert(
        STATUS.to_owned(),
        Tag::String(raid.status.name().to_owned()),
    );
    packed.insert(CENTER.to_owned(), Tag::IntArray(raid.center.to_vec()));
    packed.insert(
        HEROES.to_owned(),
        Tag::List(
            raid.heroes
                .iter()
                .map(|hero| Tag::from_uuid(hero.0))
                .collect(),
        ),
    );
    packed
}
