use calcite_data::damage_tags::{
    IS_EXPLOSION, IS_FIRE, NO_KNOCKBACK, SULFUR_CUBE_WITH_BLOCK_IMMUNE_TO,
};
use calcite_data::game_rule_ids::TNT_EXPLODES;

use super::super::hurt::{Place, deal_default_knockback};
use super::sulfur_fuse::{can_explode, prime};
use super::sulfur_life::swallowed;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::DamageSource;

pub fn hurt(
    entity: &mut Entity,
    source: &DamageSource,
    amount: f32,
    place: &Place,
    effects: &mut Vec<Effect>,
) -> Option<bool> {
    if !swallowed(entity) {
        return None;
    }
    if can_explode(entity) {
        let tnt_explodes = place.world.rules.boolean(TNT_EXPLODES);
        if source.is(IS_FIRE) || source.burning_arrow.is_some() {
            prime(entity, false, tnt_explodes, effects);
        } else if source.is(IS_EXPLOSION) {
            prime(entity, true, tnt_explodes, effects);
        }
    }
    if !source.is(SULFUR_CUBE_WITH_BLOCK_IMMUNE_TO) {
        return None;
    }
    if !source.is(NO_KNOCKBACK) {
        deal_default_knockback(entity, source, amount, effects);
    }
    Some(true)
}
