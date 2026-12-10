use calcite_ai::brain::mobs::nautilus::init_memories;
use calcite_data::entity_data_ids::ZOMBIE_NAUTILUS_DATA_VARIANT_ID;
use calcite_data::entity_type_id;
use calcite_random::RandomSource;

use super::super::sheep::in_biome_tag;
use super::super::spawn::{
    Circumstances, Jockey, SpawnHost, SpawnReason, finalize_spawn_in, select_variant,
};
use super::super::variants::set_key_in;
use super::super::{MobState, drowned, mob_mut, state};
use super::{VARIANT_REGISTRY, ZOMBIE_NAUTILUS, nautilus};
use crate::game::entities::entity::Entity;

const JOCKEY_CHANCE: f32 = 0.5;
const MORE_DROWNED: &str = "minecraft:more_frequent_drowned_spawns";

pub fn finalize_spawn(entity: &mut Entity, spawn: &Circumstances, random: &mut impl RandomSource) {
    let Some(zombie) = nautilus(entity).map(|nautilus| nautilus.zombie) else {
        return;
    };
    if zombie && let Some(variant) = select_variant(VARIANT_REGISTRY, &spawn.context(), random) {
        set_key_in(
            &mut entity.data,
            ZOMBIE_NAUTILUS_DATA_VARIANT_ID,
            VARIANT_REGISTRY,
            variant,
        );
    }
    if let Some(thinker) = mob_mut(&mut entity.behavior).thinker.as_deref_mut() {
        init_memories(&mut thinker.mind.memories, random);
    }
}

pub fn ride_out(
    drowned: &mut Entity,
    spawn: &Circumstances,
    random: &mut impl RandomSource,
    host: &mut dyn SpawnHost,
) {
    if !matches!(spawn.reason, SpawnReason::Natural | SpawnReason::Structure) {
        return;
    }
    let Some(rider) = state(drowned).filter(|mob| drowned::trident_in(&mob.equipment)) else {
        return;
    };
    if random.next_float() >= JOCKEY_CHANCE
        || MobState::baby(rider)
        || in_biome_tag(MORE_DROWNED, spawn.biome)
    {
        return;
    }
    let Some(mut mount) = entity_type_id(ZOMBIE_NAUTILUS).and_then(|kind| host.create(kind)) else {
        return;
    };
    if spawn.reason == SpawnReason::Structure {
        mob_mut(&mut mount.behavior).persistence_required = true;
    }
    mount.body.rotation = [drowned.body.rotation[0], 0.0];
    mount.snap_to(drowned.body.position);
    finalize_spawn_in(&mut mount, spawn, random, &mut None, host);
    host.mount(Jockey::New(Box::new(mount)));
    host.witness(drowned);
}
