use calcite_java::mth::wrap_degrees;
use calcite_nbt::Tag;

use super::super::nbt_path::compounds_match;
use super::super::target::{Target, View};
use super::{ENTITY_TYPES, Expectation, Filter};
use crate::game::Game;
use crate::game::entities::Fields;

impl Game {
    pub(super) fn matches(&self, filter: &Filter, (target, view): (Target, View)) -> bool {
        match filter {
            Filter::Alive => view.is_alive(),
            Filter::Name { name, inverted } => (view.plain_name() == *name) != *inverted,
            Filter::GameMode { mode, inverted } => view
                .player()
                .is_some_and(|player| (player.game_mode == *mode) != *inverted),
            Filter::Team { name, inverted } => {
                let team = self.view_team(view).map_or("", |team| team.name.as_str());
                (team == name) != *inverted
            }
            Filter::Type { id, inverted } => (id == view.type_name()) != *inverted,
            Filter::TypeTag { tag, inverted } => tagged(view, tag) != *inverted,
            Filter::Tag { tag, inverted } => view.matches_tag(tag) != *inverted,
            Filter::Nbt { tag, inverted } => {
                if let (View::Entity(level, entity), Some(Tag::Compound(pattern)), 1) =
                    (view, tag.get("data"), tag.len())
                {
                    let found = self.entities[level].custom_data_to_match(entity.id);
                    return found.is_some_and(|data| {
                        data.is_some_and(|data| compounds_match(pattern, data))
                    }) != *inverted;
                }
                let data = match view {
                    View::Player(player) => {
                        Some(self.player_data_to_match(player, Fields::KeysOf(tag)))
                    }
                    View::Entity(level, entity) => {
                        self.entities[level].data_to_match(entity.id, Fields::KeysOf(tag))
                    }
                };
                data.is_some_and(|data| compounds_match(tag, &data)) != *inverted
            }
            Filter::Scores(expected) => view.with_holder_key(|holder| {
                expected.iter().all(|(objective, range)| {
                    self.scoreboard
                        .objective_remembered(objective)
                        .and_then(|objective| self.scoreboard.score_keyed(holder, objective))
                        .is_some_and(|score| range.matches(score.value))
                })
            }),
            Filter::Advancements(expected) => view.player().is_some_and(|player| {
                expected
                    .iter()
                    .all(|(advancement, expectation)| match expectation {
                        Expectation::Done(done) => {
                            player.advancement_done(advancement) == Some(*done)
                        }
                        Expectation::Criteria(criteria) => {
                            player.advancement_done(advancement).is_some()
                                && criteria.iter().all(|(criterion, done)| {
                                    player.criterion_done(advancement, criterion) == Some(*done)
                                })
                        }
                    })
            }),
            Filter::Predicate { id, inverted } => self
                .selector_predicate(id, target, view)
                .is_some_and(|held| held != *inverted),
            Filter::Rotation { pitch, min, max } => {
                let [yaw, x_rotation] = view.rotation();
                let rotation = wrap_degrees(if *pitch { x_rotation } else { yaw });
                if min > max {
                    rotation >= *min || rotation <= *max
                } else {
                    rotation >= *min && rotation <= *max
                }
            }
            Filter::Level(level) => view
                .player()
                .is_some_and(|player| level.matches(player.experience_level())),
        }
    }
}

fn tagged(view: View, tag: &str) -> bool {
    let Some(kind) = view.type_id() else {
        return false;
    };
    calcite_data::tags()
        .get(ENTITY_TYPES, tag)
        .is_some_and(|entries| entries.contains(&kind))
}

impl Game {
    fn selector_predicate(&self, id: &str, target: Target, view: View) -> Option<bool> {
        let predicate = calcite_loot::loot_predicate(id)?;
        let this = calcite_loot::EntityParams {
            this: self.loot_facts(target)?,
            ..calcite_loot::EntityParams::default()
        };
        let level = &self.shared.world.levels[view.level()];
        Some(level.holds_drawing_shared(&predicate, view.position(), &this))
    }
}
