use crate::context::EntityFacts;
use crate::entity_tests::{Place, entity_matches};
use crate::{
    AdvancementFacts, AdvancementTest, EntityPredicate, INPUT_KEYS, LightningTest, PlayerFacts,
    PlayerTest,
};

fn stat_value(player: &PlayerFacts, kind: usize, value: usize) -> i32 {
    player
        .stats
        .iter()
        .find(|(key, _)| *key == (kind, value))
        .map_or(0, |(_, count)| *count)
}

fn advancement_matches(test: &AdvancementTest, progress: &AdvancementFacts) -> bool {
    match test {
        AdvancementTest::Done(done) => progress.done == *done,
        AdvancementTest::Criteria(criteria) => criteria.iter().all(|(name, done)| {
            progress
                .criteria
                .iter()
                .find(|(known, _)| known == name)
                .is_some_and(|(_, obtained)| obtained == done)
        }),
    }
}

fn input_matches(wanted: &[Option<bool>; INPUT_KEYS], input: u8) -> bool {
    wanted
        .iter()
        .enumerate()
        .all(|(bit, key)| key.is_none_or(|pressed| pressed == (input & (1 << bit) != 0)))
}

fn looking_at_matches(
    test: &EntityPredicate,
    player: &PlayerFacts,
    facts: &EntityFacts,
    place: &Place<'_>,
) -> bool {
    let from_player = Place {
        origin: facts.position,
        level: place.level,
    };
    player
        .looking_at
        .as_deref()
        .is_some_and(|seen| entity_matches(test, seen, &from_player))
}

pub fn player_matches(test: &PlayerTest, facts: &EntityFacts, place: &Place<'_>) -> bool {
    let Some(player) = facts.player.as_deref() else {
        return false;
    };
    test.level.matches(player.level)
        && test.food.matches(player.food)
        && test.saturation.matches(f64::from(player.saturation))
        && test
            .game_modes
            .as_ref()
            .is_none_or(|modes| modes.contains(&player.game_mode))
        && test.stats.iter().all(|stat| {
            stat.range
                .matches(stat_value(player, stat.kind, stat.value))
        })
        && test
            .recipes
            .iter()
            .all(|(recipe, known)| player.recipes.contains(recipe) == *known)
        && test.advancements.iter().all(|(name, wanted)| {
            player
                .advancements
                .iter()
                .find(|(known, _)| known == name)
                .is_some_and(|(_, progress)| advancement_matches(wanted, progress))
        })
        && test
            .looking_at
            .as_deref()
            .is_none_or(|seen| looking_at_matches(seen, player, facts, place))
        && test
            .input
            .as_ref()
            .is_none_or(|wanted| input_matches(wanted, player.input))
}

pub fn lightning_matches(test: &LightningTest, facts: &EntityFacts, place: &Place<'_>) -> bool {
    let Some(bolt) = facts.lightning.as_deref() else {
        return false;
    };
    test.fire.matches(bolt.fire)
        && test.struck.as_deref().is_none_or(|struck| {
            bolt.struck
                .iter()
                .any(|hit| entity_matches(struck, hit, place))
        })
}
