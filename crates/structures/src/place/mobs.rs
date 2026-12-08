use calcite_nbt::Tag;
use calcite_random::RandomSource;
use calcite_worldgen::seeding::AnyRandom;
use calcite_worldgen::template::{
    Bystanders, Site, SpawnedEntity, Spawning, TemplateLevel, finalize_spawn,
};

use crate::definition::biome_tag;
use crate::place::tuning::placement;

pub const DROWNED: &str = "minecraft:drowned";
const CHICKEN: &str = "minecraft:chicken";
const ZOMBIE_NAUTILUS: &str = "minecraft:zombie_nautilus";
const MOUNT_VARIANT_CHOICES: i32 = 1;
const MOUNT_ATTACK_COOLDOWN_SPREAD: i32 = 1201;
const FREQUENT_DROWNED: &str = "minecraft:more_frequent_drowned_spawns";
const PERSISTENT: &str = "PersistenceRequired";
const PASSENGERS: &str = "Passengers";

pub fn spawn_mob<L: TemplateLevel>(
    (level, random): (&mut L, &mut L::Random),
    spawning: &mut Spawning,
    kind: &'static str,
    pos: [i32; 3],
    persistent: bool,
) {
    let mut spawned = SpawnedEntity::new(
        kind,
        [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]),
            f64::from(pos[2]) + 0.5,
        ],
        None,
    );
    if persistent {
        spawned.tag.insert(PERSISTENT.to_owned(), Tag::Byte(1));
    }
    spawning.finalize.run(&mut spawned, (level, random));
    spawned.constructed = true;
    spawning.entities.extend(level.join(spawned));
}

pub fn draw_finalize(
    spawned: &mut SpawnedEntity,
    site: &Site,
    level_random: &mut AnyRandom,
    _: &dyn Bystanders,
) {
    if spawned.kind == DROWNED {
        let frequent = biome_tag(FREQUENT_DROWNED).contains(&site.biome);
        if let Some((mount, persistent)) = draw_drowned(level_random, frequent) {
            carry(spawned, mount, persistent);
        }
        return;
    }
    finalize_spawn(level_random);
    if placement()
        .mansion
        .armed
        .iter()
        .any(|armed| armed == spawned.kind)
    {
        level_random.next_float();
    }
}

fn carry(spawned: &mut SpawnedEntity, mount: &'static str, persistent: bool) {
    let mut carrier = SpawnedEntity::new(mount, spawned.position, None);
    if persistent {
        carrier.tag.insert(PERSISTENT.to_owned(), Tag::Byte(1));
    }
    let rider = std::mem::replace(spawned, carrier);
    spawned.tag.insert(
        PASSENGERS.to_owned(),
        Tag::List(vec![Tag::Compound(rider.tag)]),
    );
}

fn draw_drowned(
    level_random: &mut AnyRandom,
    frequent_biome: bool,
) -> Option<(&'static str, bool)> {
    let odds = &placement().drowned;
    finalize_spawn(level_random);
    level_random.next_float();
    let baby = level_random.next_float() < odds.baby_chance;
    let mut mount = None;
    if baby
        && f64::from(level_random.next_float()) >= odds.jockey_chance
        && f64::from(level_random.next_float()) < odds.jockey_chance
    {
        finalize_spawn(level_random);
        mount = Some((CHICKEN, false));
    }
    level_random.next_float();
    let armed = f64::from(level_random.next_float()) > odds.armed_chance;
    let trident = armed && level_random.next_int_bounded(odds.weapons) < odds.tridents;
    if armed {
        level_random.next_float();
    }
    level_random.next_float();
    if trident && level_random.next_float() < odds.mount_chance && !baby && !frequent_biome {
        level_random.next_int_bounded(MOUNT_VARIANT_CHOICES);
        level_random.next_int_bounded(MOUNT_ATTACK_COOLDOWN_SPREAD);
        finalize_spawn(level_random);
        mount = Some((ZOMBIE_NAUTILUS, true));
    }
    mount
}
