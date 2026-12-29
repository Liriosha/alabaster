use crate::outbox::Outbox;
use calcite_data::attribute_ids::ARMOR as ARMOR_ATTRIBUTE;
use calcite_java::mth::{ceil, floor};

use super::super::scoreboard::{
    AIR, ARMOR, CriteriaChange, EXPERIENCE, FOOD, HEALTH, Holder, LEVEL, Packets, Scoreboard,
    stat_criteria,
};
use super::PlayListener;
use super::sight::Signal;
use super::stats::{Custom, custom_criteria};
use crate::game::send;

const USED: &str = "minecraft:used";

pub struct Scores<'a> {
    pub board: &'a mut Scoreboard,
    pub to_others: &'a mut Packets,
}

struct Readings {
    health: f32,
    food: i32,
    air: i32,
    armor: i32,
    experience: i32,
    level: i32,
}

pub struct Recorded {
    health: f32,
    food: i32,
    air: i32,
    armor: i32,
    experience: i32,
    level: i32,
}

impl Default for Recorded {
    fn default() -> Recorded {
        Recorded {
            health: f32::from_bits(1),
            food: i32::MIN,
            air: i32::MIN,
            armor: i32::MIN,
            experience: i32::MIN,
            level: i32::MIN,
        }
    }
}

impl Recorded {
    fn changes(&mut self, now: &Readings) -> Vec<(&'static str, i32)> {
        let mut changes = Vec::new();
        if now.health != self.health {
            self.health = now.health;
            changes.push((HEALTH, ceil(now.health)));
        }
        let counters = [
            (&mut self.food, now.food, FOOD),
            (&mut self.air, now.air, AIR),
            (&mut self.armor, now.armor, ARMOR),
            (&mut self.experience, now.experience, EXPERIENCE),
            (&mut self.level, now.level, LEVEL),
        ];
        for (recorded, value, criteria) in counters {
            if value != *recorded {
                *recorded = value;
                changes.push((criteria, value));
            }
        }
        changes
    }
}

impl PlayListener {
    pub fn score_holder(&self, board: &Scoreboard) -> Holder {
        Holder::new(
            self.profile.name.clone(),
            Some(self.display_component(board)),
        )
    }

    pub(super) fn award_stat(
        &mut self,
        stat: Custom,
        count: i32,
        commands: &Outbox,
        scores: &mut Scores,
    ) {
        self.stats.award(stat, count);
        self.update_criteria(
            custom_criteria(stat),
            CriteriaChange::Add(count),
            commands,
            scores,
        );
    }

    pub(super) fn reset_stat(&mut self, stat: Custom, commands: &Outbox, scores: &mut Scores) {
        self.stats.reset(stat);
        self.update_criteria(
            custom_criteria(stat),
            CriteriaChange::Set(0),
            commands,
            scores,
        );
    }

    pub(super) fn award_item_used(&mut self, item: u32, commands: &Outbox, scores: &mut Scores) {
        self.award_named_stat(USED, super::item_name(item), 1, commands, scores);
    }

    pub(in crate::game) fn award_item_used_in(
        &mut self,
        item: u32,
        arena: &mut super::combat::Arena,
    ) {
        self.award_item_used(item, arena.commands, arena.scores);
    }

    pub(super) fn award_named_stat(
        &mut self,
        kind: &str,
        value: &str,
        count: i32,
        commands: &Outbox,
        scores: &mut Scores,
    ) {
        self.stats.award_named(kind, value, count);
        self.update_criteria(
            &stat_criteria(kind, value),
            CriteriaChange::Add(count),
            commands,
            scores,
        );
    }

    pub(super) fn record_vitals(&mut self, commands: &Outbox, scores: &mut Scores) {
        let (_, level, experience) = self.vitals.experience();
        let readings = Readings {
            health: self.entity_data.health() + self.entity_data.absorption(),
            food: self.food.level(),
            air: self.entity_data.air(),
            armor: floor(self.attributes.value(ARMOR_ATTRIBUTE)),
            experience,
            level,
        };
        for (criteria, value) in self.recorded.changes(&readings) {
            self.update_criteria(criteria, CriteriaChange::Set(value), commands, scores);
        }
    }

    pub(super) fn signal_scores(&mut self, queued: usize, scores: &mut Scores) {
        let scored = scores.to_others.split_off(queued);
        if !scored.is_empty() {
            self.signal(Signal::ToOthers(scored));
        }
    }

    pub(super) fn update_criteria(
        &self,
        criteria: &str,
        change: CriteriaChange,
        commands: &Outbox,
        scores: &mut Scores,
    ) {
        if !scores.board.has_criteria(criteria) {
            return;
        }
        let mut packets = Vec::new();
        let holder = self.score_holder(scores.board);
        scores
            .board
            .for_all_objectives(criteria, &holder, change, &mut packets);
        for packet in &packets {
            send(commands, packet.clone());
        }
        scores.to_others.extend(packets);
    }
}
