use calcite_data::effect_ids::{NAUSEA, STRENGTH, WEAKNESS};
use calcite_data::entity_data_ids::{
    ZOMBIE_VILLAGER_DATA_CONVERTING_ID, ZOMBIE_VILLAGER_DATA_VILLAGER_DATA,
    ZOMBIE_VILLAGER_DATA_VILLAGER_DATA_FINALIZED,
};
use calcite_data::entity_type_id;
use calcite_items::EquipmentSlot;
use calcite_items::{MerchantOffer, decode_offers, encode_offers};
use calcite_nbt::{Compound, Tag};
use calcite_protocol::play::{self, EntityValue};
use calcite_random::RandomSource;

use super::combat::uuid_of;
use super::gossips::{Gossips, MAJOR_POSITIVE, MINOR_POSITIVE};
use super::hurt::Place;
use super::interact::{Held, Interacted, Interactor, Swing, held_is};
use super::villager::VillagerData;
use super::{MobKind, add_effect, mob_mut, remove_effect};
use crate::game::entities::data::SynchedData;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::{DamageSource, EffectInstance};
use crate::world::Level;

pub const ZOMBIE_VILLAGER: &str = "minecraft:zombie_villager";
pub const DATA: u8 = ZOMBIE_VILLAGER_DATA_VILLAGER_DATA;
pub const FINALIZED: u8 = ZOMBIE_VILLAGER_DATA_VILLAGER_DATA_FINALIZED;
const CONVERTING: u8 = ZOMBIE_VILLAGER_DATA_CONVERTING_ID;
const PROFESSIONS: &str = "minecraft:villager_profession";
const GOLDEN_APPLE: &str = "minecraft:golden_apple";
const CURING_BLOCKS: &str = "minecraft:speeds_up_zombie_villager_curing";
const CONVERSION_WAIT_MIN: i32 = 3600;
const CONVERSION_WAIT_SPREAD: i32 = 2401;
const CURE_EVENT: u8 = 16;
const SPECIAL_BLOCK_CHANCE: f32 = 0.01;
const SPECIAL_BLOCK_RADIUS: i32 = 4;
const MAX_SPECIAL_BLOCKS: i32 = 14;
const SPECIAL_BLOCK_SPEEDUP: f32 = 0.3;
const NOT_CONVERTING: i32 = -1;
const VILLAGER_DATA: u8 = calcite_data::entity_data_ids::VILLAGER_DATA_VILLAGER_DATA;
const VILLAGER_FINALIZED: u8 = calcite_data::entity_data_ids::VILLAGER_DATA_VILLAGER_DATA_FINALIZED;
const NORMAL: u8 = 2;
const HARD: u8 = 3;
const PREVENT_ARMOR_CHANGE: &str = "minecraft:prevent_armor_change";
const NAUSEA_TICKS: i32 = 200;
pub const ZOMBIFY_EVENT: i32 = 1026;
pub const CURE_FINISH_EVENT: i32 = 1027;
const CURED_MAJOR_POSITIVE: i32 = 20;
const CURED_MINOR_POSITIVE: i32 = 25;

#[derive(Default)]
pub struct ZombieVillager {
    pub conversion: Option<i32>,
    pub starter: Option<u128>,
    pub gossips: Option<Gossips>,
    pub offers: Option<Vec<MerchantOffer>>,
    pub xp: i32,
}

fn random_data(random: &mut impl RandomSource) -> VillagerData {
    let mut data = VillagerData::default_data();
    let count =
        calcite_data::registry(PROFESSIONS).map_or(0, |professions| professions.entries.len());
    if count > 0 {
        data.profession = random.next_int_bounded(count as i32);
    }
    data
}

pub fn constructed(data: &mut SynchedData, random: &mut impl RandomSource) {
    random_data(random).define(data, DATA);
}

pub fn of(entity: &Entity) -> Option<&ZombieVillager> {
    match &super::state(entity)?.kind {
        MobKind::Zombie(zombie) => zombie.villager.as_deref(),
        _ => None,
    }
}

fn of_mut(entity: &mut Entity) -> Option<&mut ZombieVillager> {
    match &mut super::state_mut(entity)?.kind {
        MobKind::Zombie(zombie) => zombie.villager.as_deref_mut(),
        _ => None,
    }
}

impl ZombieVillager {
    pub fn remove_when_far_away(&self) -> bool {
        self.conversion.is_none() && self.xp == 0
    }

    pub fn save(&self, data: &SynchedData, put: &mut impl FnMut(&str, Tag)) {
        put("VillagerData", VillagerData::of(data, DATA).save());
        put(
            "VillagerDataFinalized",
            Tag::Byte(i8::from(data.boolean(FINALIZED))),
        );
        if let Some(offers) = &self.offers {
            put("Offers", encode_offers(offers));
        }
        if let Some(gossips) = &self.gossips {
            put("Gossips", gossips.save());
        }
        put(
            "ConversionTime",
            Tag::Int(self.conversion.unwrap_or(NOT_CONVERTING)),
        );
        if let Some(starter) = self.starter {
            put("ConversionPlayer", Tag::from_uuid(starter));
        }
        put("Xp", Tag::Int(self.xp));
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData, random: &mut impl RandomSource) {
        let villager = tag.get("VillagerData").and_then(VillagerData::load);
        if tag.boolean("VillagerDataFinalized").unwrap_or(false) || villager.is_some() {
            data.set(FINALIZED, EntityValue::Bool(true));
            villager
                .unwrap_or_else(|| random_data(random))
                .store(data, DATA);
        }
        self.offers = tag.get("Offers").and_then(decode_offers);
        self.gossips = tag.list("Gossips").map(Gossips::load);
        match tag.int("ConversionTime").unwrap_or(NOT_CONVERTING) {
            NOT_CONVERTING => {
                data.set(CONVERTING, EntityValue::Bool(false));
                self.conversion = None;
            }
            time => {
                self.starter = uuid_of(tag.get("ConversionPlayer"));
                self.conversion = Some(time);
                data.set(CONVERTING, EntityValue::Bool(true));
            }
        }
        self.xp = tag.int("Xp").unwrap_or(0);
    }
}

pub fn set_villager_data(entity: &mut Entity, villager: VillagerData) {
    if VillagerData::of(&entity.data, DATA).profession != villager.profession
        && let Some(zombie) = of_mut(entity)
    {
        zombie.offers = None;
    }
    villager.store(&mut entity.data, DATA);
}

pub fn finalize_type(entity: &mut Entity, biome: Option<u32>) {
    if of(entity).is_some() {
        super::villager::finalize_type(&mut entity.data, FINALIZED, DATA, biome);
    }
}

fn strength(time: i32) -> EffectInstance {
    EffectInstance::new(STRENGTH, time, 0, false, true)
}

pub fn set_type(entity: &mut Entity, kind: i32) {
    if of(entity).is_none() {
        return;
    }
    let mut villager = VillagerData::of(&entity.data, DATA);
    villager.kind = kind;
    villager.store(&mut entity.data, DATA);
    entity.data.set(FINALIZED, EntityValue::Bool(true));
}

pub fn resumed_cure_event(entity: &Entity) -> Option<Vec<u8>> {
    of(entity)?.conversion?;
    Some(play::entity_event(entity.id, CURE_EVENT))
}

pub fn resume_conversion(entity: &mut Entity) {
    let Some(time) = of(entity).and_then(|zombie| zombie.conversion) else {
        return;
    };
    let mut ignored = Vec::new();
    remove_effect(entity, WEAKNESS, &mut ignored);
    add_effect(entity, strength(time), &mut ignored);
}

fn start_converting(entity: &mut Entity, starter: u128, time: i32, effects: &mut Vec<Effect>) {
    let id = entity.id;
    let Some(zombie) = of_mut(entity) else {
        return;
    };
    zombie.starter = Some(starter);
    zombie.conversion = Some(time);
    entity.data.set(CONVERTING, EntityValue::Bool(true));
    remove_effect(entity, WEAKNESS, effects);
    add_effect(entity, strength(time), effects);
    effects.push(Effect::ToTrackers(play::entity_event(id, CURE_EVENT)));
}

pub fn interact(entity: &mut Entity, player: &Interactor) -> Option<Interacted> {
    of(entity)?;
    if !held_is(player.held, GOLDEN_APPLE) {
        return None;
    }
    if !mob_mut(&mut entity.behavior).living.effects.has(WEAKNESS) {
        return Some(Interacted {
            swing: Some(Swing::Silent),
            held: Held::Kept,
            effects: Vec::new(),
        });
    }
    let time = entity.random.next_int_bounded(CONVERSION_WAIT_SPREAD) + CONVERSION_WAIT_MIN;
    let mut effects = Vec::new();
    start_converting(entity, player.uuid, time, &mut effects);
    Some(Interacted {
        swing: Some(Swing::Server),
        held: Held::Consumed,
        effects,
    })
}

fn conversion_progress(entity: &mut Entity, level: &Level) -> i32 {
    let mut amount = 1;
    if entity.random.next_float() >= SPECIAL_BLOCK_CHANCE {
        return amount;
    }
    let [x, y, z] = entity.body.position.map(|axis| axis as i32);
    let mut special = 0;
    for xx in x - SPECIAL_BLOCK_RADIUS..x + SPECIAL_BLOCK_RADIUS {
        for yy in y - SPECIAL_BLOCK_RADIUS..y + SPECIAL_BLOCK_RADIUS {
            for zz in z - SPECIAL_BLOCK_RADIUS..z + SPECIAL_BLOCK_RADIUS {
                if special >= MAX_SPECIAL_BLOCKS {
                    return amount;
                }
                if level.block([xx, yy, zz]).is_in_tag(CURING_BLOCKS) {
                    if entity.random.next_float() < SPECIAL_BLOCK_SPEEDUP {
                        amount += 1;
                    }
                    special += 1;
                }
            }
        }
    }
    amount
}

pub fn tick_conversion(entity: &mut Entity, level: &Level, alive: bool) -> Option<Effect> {
    if !alive || of(entity)?.conversion.is_none() {
        return None;
    }
    let amount = conversion_progress(entity, level);
    let zombie = of_mut(entity)?;
    let time = zombie.conversion? - amount;
    zombie.conversion = Some(time);
    (time <= 0).then_some(Effect::Cure)
}

pub fn carry_finalized(zombie: &mut Entity, villager: &Entity) {
    zombie.data.set(
        FINALIZED,
        EntityValue::Bool(villager.data.boolean(VILLAGER_FINALIZED)),
    );
}

pub fn carry_villager(zombie: &mut Entity, villager: &Entity) {
    let Some(source) = super::villager_of(villager) else {
        return;
    };
    let (gossips, offers, xp) = (source.gossips.copy(), source.offers.clone(), source.xp);
    set_villager_data(zombie, VillagerData::of(&villager.data, VILLAGER_DATA));
    if let Some(target) = of_mut(zombie) {
        target.gossips = Some(gossips);
        target.offers = Some(offers.unwrap_or_default());
        target.xp = xp;
    }
}

pub fn cure_into(zombie: &Entity, villager: &mut Entity) {
    let Some(source) = of(zombie) else {
        return;
    };
    let (gossips, offers, xp) = (source.gossips.clone(), source.offers.clone(), source.xp);
    villager.data.set(
        VILLAGER_FINALIZED,
        EntityValue::Bool(zombie.data.boolean(FINALIZED)),
    );
    VillagerData::of(&zombie.data, DATA).store(&mut villager.data, VILLAGER_DATA);
    let Some(target) = super::villager_of_mut(villager) else {
        return;
    };
    if let Some(gossips) = gossips {
        target.gossips.put_all(&gossips);
    }
    if let Some(offers) = offers {
        target.offers = Some(offers);
    }
    target.xp = xp;
}

pub fn starter(zombie: &Entity) -> Option<u128> {
    of(zombie)?.starter
}

pub fn zombifying_killer(victim: &Entity, source: &DamageSource, place: &Place) -> Option<u128> {
    let killer = source.causing.as_ref()?;
    let villager = matches!(super::state(victim)?.kind, MobKind::Villager(_));
    let zombie = super::instance_of(killer.kind, entity_type_id(super::zombie::ZOMBIE)?);
    (villager && zombie && place.world.difficulty >= NORMAL).then_some(killer.uuid)
}

pub fn villager_perishes(killer: &mut Entity, difficulty: u8) -> bool {
    difficulty != HARD && killer.random.next_boolean()
}

fn type_index(slot: EquipmentSlot) -> usize {
    match slot {
        EquipmentSlot::OffHand | EquipmentSlot::Legs => 1,
        EquipmentSlot::Chest => 2,
        EquipmentSlot::Head => 3,
        EquipmentSlot::MainHand
        | EquipmentSlot::Feet
        | EquipmentSlot::Body
        | EquipmentSlot::Saddle => 0,
    }
}

pub fn drop_preserved_equipment(
    zombie: &mut Entity,
    villager: &mut Entity,
    effects: &mut Vec<Effect>,
) {
    let equipment = &mut mob_mut(&mut zombie.behavior).equipment;
    let mut kept = Vec::new();
    for slot in EquipmentSlot::VALUES {
        let Some(stack) = equipment.get(slot) else {
            continue;
        };
        if stack.has_enchantment_effect(PREVENT_ARMOR_CHANGE) {
            kept.push((type_index(slot), stack.clone()));
        } else if equipment.is_preserved(slot)
            && let Some(stack) = equipment.set(slot, None)
        {
            effects.push(Effect::Drop(stack));
        }
    }
    let Some(target) = super::villager_of_mut(villager) else {
        return;
    };
    for (index, stack) in kept {
        target.inventory.set(index, Some(stack));
    }
}

pub fn reward_curer(villager: &mut Entity, curer: u128) {
    if let Some(target) = super::villager_of_mut(villager) {
        target
            .gossips
            .add(curer, MAJOR_POSITIVE, CURED_MAJOR_POSITIVE);
        target
            .gossips
            .add(curer, MINOR_POSITIVE, CURED_MINOR_POSITIVE);
    }
}

pub fn nauseate(villager: &mut Entity, effects: &mut Vec<Effect>) {
    add_effect(
        villager,
        EffectInstance::new(NAUSEA, NAUSEA_TICKS, 0, false, true),
        effects,
    );
}

pub fn remake_villager_brain(villager: &mut Entity) {
    let Entity {
        random,
        behavior,
        data,
        ..
    } = villager;
    super::thinker::remake_brain(mob_mut(behavior), data, random);
}
