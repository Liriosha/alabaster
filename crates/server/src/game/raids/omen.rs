use calcite_data::env_ids::CAN_START_RAID;
use calcite_data::game_rule_ids::RAIDS;
use calcite_world::Occupancy;

use super::super::Game;
use super::super::spawning::is_village_poi;
use crate::messages::ConnectionId;
use crate::world::raids::{MAX_OMEN_LEVEL, Raid};

const POI_RADIUS: i32 = 64;
const RAID_TRIGGER: &str = "minecraft:raid_trigger";

impl Game {
    pub(in crate::game) fn create_or_extend_raid(
        &mut self,
        id: ConnectionId,
        origin: [i32; 3],
        amplifier: i32,
    ) {
        let Some(player) = self.player(id) else {
            return;
        };
        if player.is_spectator() {
            return;
        }
        let level = player.level_index();
        if !self.shared.world.rules.boolean(RAIDS) {
            return;
        }
        let at = &self.shared.world.levels[level];
        if !at.block_flag(CAN_START_RAID, origin) {
            return;
        }
        let center = village_center(at, origin);
        let difficulty = self.shared.difficulty();
        let raids = &mut self.shared.world.levels[level].raids;
        let raid = match raids.raid_at(center) {
            Some(found) => found,
            None => raids.add(Raid::new(center, difficulty)),
        };
        let found = raids
            .get_mut(raid)
            .expect("the raid was just found or added");
        let absorbed = (!found.started || found.omen_level < MAX_OMEN_LEVEL)
            .then(|| found.absorb_omen(amplifier));
        raids.set_dirty();
        if absorbed == Some(true) {
            let mut others = Vec::new();
            self.with_arena(id, &mut others, |player, arena| {
                player.award_custom_stat(RAID_TRIGGER, arena.commands, arena.scores);
                player.trigger_voluntary_exile(arena);
            });
            self.broadcast_from(id, &others);
        }
    }
}

fn village_center(level: &crate::world::Level, origin: [i32; 3]) -> [i32; 3] {
    let records =
        level
            .poi
            .borrow_mut()
            .in_range(&is_village_poi, origin, POI_RADIUS, Occupancy::IsOccupied);
    if records.is_empty() {
        return origin;
    }
    let mut total = [0.0f64; 3];
    for record in &records {
        for (axis, sum) in total.iter_mut().enumerate() {
            *sum += f64::from(record.pos[axis]);
        }
    }
    let scale = 1.0 / records.len() as f64;
    total.map(|axis| (axis * scale).floor() as i32)
}
