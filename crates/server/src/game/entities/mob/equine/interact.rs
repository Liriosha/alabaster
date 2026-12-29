use calcite_items::EquipmentSlot;

use super::super::interact::{Held, Interacted, Interactor, Swing, equip_on_target, held_is};
use super::super::wearing::{equippable_in_slot, set_item_slot};
use super::super::{mob_mut, state};
use super::chest::{equip_chest, has_chest};
use super::eating::fed_food;
use super::steed::{EATING, set_flag, tamed};
use super::{Breed, breed_of, is_food, steed_of};
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;

const GOLDEN_DANDELION: &str = "minecraft:golden_dandelion";
const CHEST: &str = "minecraft:chest";
const CAMEL_SEATS: usize = 2;

fn done(swing: Swing, held: Held, effects: Vec<Effect>) -> Option<Interacted> {
    Some(Interacted {
        swing: Some(swing),
        held,
        effects,
    })
}

pub fn interact(entity: &mut Entity, player: &Interactor) -> Option<Interacted> {
    let baby = state(entity)?.baby();
    let tame = tamed(&entity.data);
    let breed = breed_of(entity);
    if breed.camel() {
        return camel_interact(entity, player, baby);
    }
    if breed == Breed::Skeleton {
        return if tame {
            steed_interact(entity, player)
        } else {
            Some(Interacted::pass())
        };
    }
    let vehicle = !entity.passengers.is_empty();
    let opens_inventory = !baby && tame && player.secondary;
    let age_locking = breed != Breed::Zombie && baby && player.is_holding(GOLDEN_DANDELION);
    if vehicle || opens_inventory || age_locking || player.held.is_empty() {
        return steed_interact(entity, player);
    }
    if is_food(entity, player.held) {
        let mut effects = Vec::new();
        if !fed_food(entity, player, &mut effects) {
            return Some(Interacted::pass());
        }
        return done(Swing::Server, Held::Consumed, effects);
    }
    if !tame {
        let mut effects = Vec::new();
        super::make_mad(entity, &mut effects);
        return done(Swing::Predicted, Held::Kept, effects);
    }
    let chestless = breed.carries_chests() && !has_chest(&entity.data);
    if chestless && held_is(player.held, CHEST) {
        let mut effects = Vec::new();
        equip_chest(entity, &mut effects);
        return done(Swing::Predicted, Held::Consumed, effects);
    }
    steed_interact(entity, player)
}

fn steed_interact(entity: &mut Entity, player: &Interactor) -> Option<Interacted> {
    let baby = state(entity)?.baby();
    if !entity.passengers.is_empty() || baby {
        return None;
    }
    if tamed(&entity.data) && player.secondary {
        return done(
            Swing::Predicted,
            Held::Kept,
            vec![Effect::OpenMount(player.uuid)],
        );
    }
    if !player.held.is_empty() {
        let equipped = equip_on_target(entity, player.held);
        if equipped.swing.is_some() {
            return Some(equipped);
        }
        if let Some(worn) = equip_body_armor(entity, player) {
            return Some(worn);
        }
    }
    done(Swing::Predicted, Held::Kept, ride(entity, player))
}

fn equip_body_armor(entity: &mut Entity, player: &Interactor) -> Option<Interacted> {
    let wearing = state(entity)?.equipment.get(EquipmentSlot::Body).is_some();
    if wearing || !equippable_in_slot(entity, player.held, EquipmentSlot::Body) {
        return None;
    }
    let mut effects = Vec::new();
    set_item_slot(
        entity,
        EquipmentSlot::Body,
        Some(player.held.copy_with_count(1)),
        &mut effects,
    );
    mob_mut(&mut entity.behavior)
        .equipment
        .set_guaranteed_drop(EquipmentSlot::Body);
    done(Swing::Predicted, Held::Consumed, effects)
}

fn ride(entity: &mut Entity, player: &Interactor) -> Vec<Effect> {
    let Entity { data, behavior, .. } = entity;
    set_flag(data, EATING, false);
    steed_of(behavior).clear_standing(data);
    vec![Effect::Ride(player.uuid)]
}

fn camel_interact(entity: &mut Entity, player: &Interactor, baby: bool) -> Option<Interacted> {
    if player.secondary && !baby {
        return done(
            Swing::Predicted,
            Held::Kept,
            vec![Effect::OpenMount(player.uuid)],
        );
    }
    if !player.held.is_empty() {
        let equipped = equip_on_target(entity, player.held);
        if equipped.swing.is_some() {
            return Some(equipped);
        }
    }
    if is_food(entity, player.held) {
        let mut effects = Vec::new();
        if !fed_food(entity, player, &mut effects) {
            return Some(Interacted::pass());
        }
        return done(Swing::Server, Held::Consumed, effects);
    }
    if entity.passengers.len() < CAMEL_SEATS && !baby {
        return done(Swing::Silent, Held::Kept, ride(entity, player));
    }
    if baby && player.is_holding(GOLDEN_DANDELION) {
        return None;
    }
    Some(Interacted::pass())
}
