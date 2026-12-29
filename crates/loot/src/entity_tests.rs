use crate::{
    DamageSourcePredicate, DistanceTest, EffectTest, EntityFlags, EntityPart, EntityPredicate,
    MovementTest, TagTest, WornSlot,
};
use calcite_data::BlockState;
use calcite_nbt::compounds_match;
use calcite_physics::{AFFECTING_OFFSET, SUPPORT_OFFSET, on_pos_below};

use crate::conditions::tool_matches;
use crate::context::{BlockSource, EntityFacts};
use crate::location_tests::location_matches;

const TICKS_PER_SECOND: f64 = 20.0;

pub struct Place<'a> {
    pub origin: [f64; 3],
    pub level: &'a dyn BlockSource,
}

fn in_bounds(value: i32, (min, max): (Option<i32>, Option<i32>)) -> bool {
    min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
}

pub fn distance_matches(test: &DistanceTest, origin: [f64; 3], position: [f64; 3]) -> bool {
    let [xd, yd, zd] = [0, 1, 2].map(|axis| (origin[axis] - position[axis]) as f32);
    test.x.matches(f64::from(xd.abs()))
        && test.y.matches(f64::from(yd.abs()))
        && test.z.matches(f64::from(zd.abs()))
        && test.horizontal.matches_sqr(f64::from(xd * xd + zd * zd))
        && test
            .absolute
            .matches_sqr(f64::from(xd * xd + yd * yd + zd * zd))
}

fn flags_match(flags: &EntityFlags, facts: &EntityFacts) -> bool {
    let state = &facts.state;
    let check = |wanted: Option<bool>, actual: bool| wanted.is_none_or(|wanted| wanted == actual);
    check(flags.on_ground, state.on_ground)
        && check(flags.on_fire, facts.on_fire)
        && check(flags.crouching, state.crouching)
        && check(flags.sprinting, state.sprinting)
        && check(flags.swimming, state.swimming)
        && check(flags.flying, facts.living && state.flying)
        && check(flags.in_water, state.in_water)
        && (!facts.living || check(flags.fall_flying, state.fall_flying))
        && (!facts.living || check(flags.baby, facts.baby))
}

fn worn_matches(slot: WornSlot, test: &crate::ToolTest, facts: &EntityFacts) -> bool {
    facts
        .worn
        .as_ref()
        .is_some_and(|worn| tool_matches(test, &worn[slot as usize]))
}

fn movement_matches(test: &MovementTest, facts: &EntityFacts) -> bool {
    let [x, y, z] = facts.state.motion.map(|axis| axis * TICKS_PER_SECOND);
    test.x.matches(x)
        && test.y.matches(y)
        && test.z.matches(z)
        && test.speed.matches_sqr(x * x + y * y + z * z)
        && test.horizontal_speed.matches_sqr(x * x + z * z)
        && test.vertical_speed.matches(y.abs())
        && test.fall_distance.matches(facts.state.fall_distance)
}

fn effects_match(tests: &[EffectTest], facts: &EntityFacts) -> bool {
    facts.living && effects_hold(tests, &facts.effects)
}

pub fn effects_hold(tests: &[EffectTest], effects: &[crate::EffectFacts]) -> bool {
    tests.iter().all(|test| {
        effects
            .iter()
            .find(|effect| effect.effect == test.effect)
            .is_some_and(|effect| {
                test.amplifier.matches(effect.amplifier)
                    && test.duration.matches(effect.duration)
                    && test.ambient.is_none_or(|ambient| ambient == effect.ambient)
                    && test.visible.is_none_or(|visible| visible == effect.visible)
            })
    })
}

fn tags_match(test: &TagTest, facts: &EntityFacts) -> bool {
    let has = |tag: &str| facts.tags.iter().any(|known| known == tag);
    test.any_of
        .as_ref()
        .is_none_or(|tags| tags.iter().any(|tag| has(tag)))
        && !test
            .none_of
            .as_ref()
            .is_some_and(|tags| tags.iter().any(|tag| has(tag)))
        && test
            .all_of
            .as_ref()
            .is_none_or(|tags| tags.iter().all(|tag| has(tag)))
}

fn below(facts: &EntityFacts, offset: f32, place: &Place<'_>) -> [i32; 3] {
    on_pos_below(facts.position, facts.state.support, offset, |support| {
        place.level.loaded_state(support).unwrap_or(BlockState::AIR)
    })
}

fn slots_match(slots: &[i32], test: &crate::ToolTest, facts: &EntityFacts) -> bool {
    slots
        .iter()
        .filter_map(|slot| facts.slots.get(*slot))
        .any(|stack| tool_matches(test, stack))
}

fn center([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5]
}

fn part_matches(part: &EntityPart, facts: &EntityFacts, place: &Place<'_>) -> bool {
    match part {
        EntityPart::Living => facts.living,
        EntityPart::Flags(flags) => flags_match(flags, facts),
        EntityPart::Worn(slot, test) => worn_matches(*slot, test, facts),
        EntityPart::Movement(test) => movement_matches(test, facts),
        EntityPart::PeriodicTick(period) => facts.state.tick_count % period == 0,
        EntityPart::Team(team) => place
            .level
            .team(&facts.score_name)
            .is_some_and(|found| *found == **team),
        EntityPart::Effects(tests) => effects_match(tests, facts),
        EntityPart::Nbt(nbt) => facts
            .saved
            .as_ref()
            .is_some_and(|saved| compounds_match(nbt, saved)),
        EntityPart::Passenger(test) => facts
            .passengers
            .iter()
            .any(|passenger| entity_matches(test, passenger, place)),
        EntityPart::Targeted(test) => facts
            .target
            .as_deref()
            .is_some_and(|target| entity_matches(test, target, place)),
        EntityPart::Tags(test) => tags_match(test, facts),
        EntityPart::Location(test) => location_matches(test, place.level, facts.position),
        EntityPart::SteppingOn(test) => {
            facts.state.on_ground
                && location_matches(
                    test,
                    place.level,
                    center(below(facts, SUPPORT_OFFSET, place)),
                )
        }
        EntityPart::MovementAffectedBy(test) => location_matches(
            test,
            place.level,
            center(below(facts, AFFECTING_OFFSET, place)),
        ),
        EntityPart::Slots(tests) => tests
            .iter()
            .all(|(slots, test)| slots_match(slots, test, facts)),
        EntityPart::Player(test) => crate::players::player_matches(test, facts, place),
        EntityPart::Lightning(test) => crate::players::lightning_matches(test, facts, place),
        EntityPart::Predicates(tests) => {
            let held = calcite_items::ItemStack::with_components(&facts.components);
            tests.iter().all(|test| test.matches(&held))
        }
    }
}

pub fn entity_matches(predicate: &EntityPredicate, facts: &EntityFacts, place: &Place<'_>) -> bool {
    predicate
        .types
        .as_ref()
        .is_none_or(|types| types.contains(&facts.kind))
        && predicate
            .distance
            .as_ref()
            .is_none_or(|distance| distance_matches(distance, place.origin, facts.position))
        && predicate.head.as_ref().is_none_or(|test| {
            facts
                .head
                .as_ref()
                .is_some_and(|stack| tool_matches(test, stack))
        })
        && predicate.mainhand.as_ref().is_none_or(|test| {
            facts
                .mainhand
                .as_ref()
                .is_some_and(|stack| tool_matches(test, stack))
        })
        && predicate.vehicle.as_ref().is_none_or(|vehicle| {
            facts
                .vehicle
                .as_deref()
                .is_some_and(|ridden| entity_matches(vehicle, ridden, place))
        })
        && predicate.sheep_sheared.is_none_or(|sheared| {
            facts
                .sheared
                .is_some_and(|actual| sheared.is_none_or(|sheared| sheared == actual))
        })
        && predicate
            .cube_size
            .is_none_or(|bounds| facts.cube_size.is_some_and(|size| in_bounds(size, bounds)))
        && predicate
            .raider
            .is_none_or(|raider| facts.raider == Some(raider))
        && predicate
            .fishing_hook
            .flatten()
            .is_none_or(|open| facts.open_water == Some(open))
        && predicate
            .components
            .iter()
            .all(|(component, value)| facts.component(*component) == Some(value))
        && predicate
            .parts
            .iter()
            .all(|part| part_matches(part, facts, place))
}

pub fn damage_source_matches(
    predicate: &DamageSourcePredicate,
    (kind, source, direct): (u32, Option<&EntityFacts>, Option<&EntityFacts>),
    place: &Place<'_>,
) -> bool {
    predicate
        .tags
        .iter()
        .all(|(types, expected)| types.contains(&kind) == *expected)
        && predicate
            .direct_entity
            .as_ref()
            .is_none_or(|test| direct.is_some_and(|facts| entity_matches(test, facts, place)))
        && predicate
            .source_entity
            .as_ref()
            .is_none_or(|test| source.is_some_and(|facts| entity_matches(test, facts, place)))
        && predicate
            .is_direct
            .is_none_or(|expected| expected == same_entity(source, direct))
}

fn same_entity(source: Option<&EntityFacts>, direct: Option<&EntityFacts>) -> bool {
    match (source, direct) {
        (None, None) => true,
        (Some(source), Some(direct)) => source.uuid == direct.uuid,
        _ => false,
    }
}
