use crate::{LootCondition, RangeTest};

use super::numbers::{float, int};
use super::{
    ATTACKING_ENTITY, BLOCK_ENTITY, BLOCK_STATE, Checker, DAMAGE_SOURCE, ENCHANTMENT_ACTIVE,
    EXPLOSION_RADIUS, LAST_DAMAGE_PLAYER, ORIGIN, PREDICATES, Scope, THIS_ENTITY, TOOL,
    target_param,
};

pub fn condition(checker: &mut Checker<'_>, scope: &Scope, condition: &LootCondition) {
    match condition {
        LootCondition::SurvivesExplosion => checker.uses(scope, &[EXPLOSION_RADIUS]),
        LootCondition::MatchBlock(block) if block.nbt.is_some() => {
            checker.uses(scope, &[BLOCK_STATE, BLOCK_ENTITY])
        }
        LootCondition::MatchBlock(_) => checker.uses(scope, &[BLOCK_STATE]),
        LootCondition::AllOf(terms) | LootCondition::AnyOf(terms) => {
            let terms_scope = scope.field("terms");
            for (index, term) in terms.iter().enumerate() {
                self::condition(checker, &terms_scope.index(index), term);
            }
        }
        LootCondition::Inverted(term) => self::condition(checker, &scope.field("term"), term),
        LootCondition::TableBonus { .. } | LootCondition::MatchTool(_) => {
            checker.uses(scope, &[TOOL])
        }
        LootCondition::RandomChance(_) | LootCondition::Weather { .. } => {}
        LootCondition::Location { .. } => checker.uses(scope, &[ORIGIN]),
        LootCondition::EntityPresent => checker.uses(scope, &[ORIGIN, THIS_ENTITY]),
        LootCondition::KilledByPlayer => checker.uses(scope, &[LAST_DAMAGE_PLAYER]),
        LootCondition::Entity { target, .. } | LootCondition::EntityUnchecked(target) => {
            checker.uses(scope, &[ORIGIN, target_param(*target)])
        }
        LootCondition::DamageSource(_) => checker.uses(scope, &[ORIGIN, DAMAGE_SOURCE]),
        LootCondition::RandomChanceWithEnchantedBonus { .. } => {
            checker.uses(scope, &[ATTACKING_ENTITY])
        }
        LootCondition::EnchantmentActive(_) => checker.uses(scope, &[ENCHANTMENT_ACTIVE]),
        LootCondition::Reference(id) => predicate(checker, scope, id),
        LootCondition::IntValue { value, range } => {
            int(checker, &scope.field("value"), value);
            bounds(checker, &scope.field("range"), range, int);
        }
        LootCondition::FloatValue { value, range } => {
            float(checker, &scope.field("value"), value);
            bounds(checker, &scope.field("range"), range, float);
        }
        LootCondition::EntityScores { target, scores } => {
            checker.uses(scope, &[target_param(*target)]);
            for (name, range) in scores {
                bounds(checker, &scope.keyed("scores", name), range, int);
            }
        }
        LootCondition::TimeCheck { range, .. } => {
            bounds(checker, &scope.field("value"), range, int)
        }
        LootCondition::EnvironmentAttribute { attribute, .. } => {
            super::numbers::attribute_origin(checker, scope, *attribute)
        }
    }
}

pub fn optional(checker: &mut Checker<'_>, scope: &Scope, found: Option<&LootCondition>) {
    if let Some(found) = found {
        condition(checker, &scope.field("condition"), found);
    }
}

pub fn value(checker: &mut Checker<'_>, scope: &Scope, found: &LootCondition) {
    match found {
        LootCondition::Reference(id) => named(checker, scope, id),
        direct => condition(checker, scope, direct),
    }
}

fn predicate(checker: &mut Checker<'_>, scope: &Scope, id: &str) {
    checker.reference(scope, PREDICATES, id, |checker, scope| {
        named(checker, scope, id)
    });
}

fn named(checker: &mut Checker<'_>, scope: &Scope, id: &str) {
    let data = checker.data;
    if let Some((_, found)) = data.predicates.iter().find(|(name, _)| &**name == id) {
        condition(checker, scope, found);
    }
}

fn bounds<T>(
    checker: &mut Checker<'_>,
    scope: &Scope,
    range: &RangeTest<T>,
    validate: fn(&mut Checker<'_>, &Scope, &T),
) {
    match range {
        RangeTest::Point(value) => validate(checker, scope, value),
        RangeTest::Line { min, max } => {
            if let Some(min) = min {
                validate(checker, &scope.field("min"), min);
            }
            if let Some(max) = max {
                validate(checker, &scope.field("max"), max);
            }
        }
    }
}
