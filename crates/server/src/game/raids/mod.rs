mod members;
mod omen;
mod spawning;
mod victory;

use calcite_data::game_rule_ids::RAIDS;

use super::Game;
use super::spawning::is_village;
use crate::world::raids::{
    MAX_CELEBRATION_TICKS, PRE_RAID_TICKS, RAID_TIMEOUT_TICKS, Raid, Status, Title,
};

pub use members::RaidEvent;

const PEACEFUL: u8 = 0;
const UPDATE_INTERVAL: i64 = 20;
const SEARCH_INTERVAL: i32 = 5;
const CELEBRATION_UPDATE: i32 = 20;
const PLAYER_UPDATE: i32 = 20;
const WAVE_SEARCH_TRIES: i32 = 8;
const SPAWN_SEARCH_TRIES: i32 = 20;
const SPAWN_ATTEMPTS: i32 = 5;
const SECTION_RADIUS: i32 = 2;
const SECTION_CENTER: i32 = 8;

impl Game {
    pub(super) fn tick_raids(&mut self, level: usize) {
        let allowed = self.shared.world.rules.boolean(RAIDS);
        self.shared.world.levels[level].raids.advance();
        for id in self.shared.world.levels[level].raids.ids() {
            let raids = &mut self.shared.world.levels[level].raids;
            let Some((raid, out)) = raids.split(id) else {
                continue;
            };
            if !allowed {
                raid.stop(out);
            }
            let stopped = raid.is_stopped();
            if stopped {
                raids.remove(id);
                self.forget_raid(level, id);
            } else {
                self.tick_raid(level, id);
            }
            self.deliver_raid_packets(level);
        }
        self.shared.world.levels[level].raids.settle();
    }

    pub(in crate::game) fn deliver_raid_packets(&mut self, level: usize) {
        let out = self.shared.world.levels[level].raids.take_outbox();
        self.deliver_boss_bar_packets(out);
    }

    fn raid_state(&self, level: usize, id: i32) -> &Raid {
        self.shared.world.levels[level]
            .raids
            .get(id)
            .expect("a ticking raid stays in the raids until it stops")
    }

    fn with_raid<T>(
        &mut self,
        level: usize,
        id: i32,
        change: impl FnOnce(&mut Raid, &mut crate::world::raids::Outbox) -> T,
    ) -> T {
        let (raid, out) = self.shared.world.levels[level]
            .raids
            .split(id)
            .expect("a ticking raid stays in the raids until it stops");
        change(raid, out)
    }

    fn tick_raid(&mut self, level: usize, id: i32) {
        match self.raid_state(level, id).status {
            Status::Ongoing => self.tick_ongoing(level, id),
            Status::Victory | Status::Loss => self.tick_celebration(level, id),
            Status::Stopped => {}
        }
    }

    fn tick_ongoing(&mut self, level: usize, id: i32) {
        let center = self.raid_state(level, id).center;
        let active = self.shared.world.levels[level].has_chunk_at(center);
        let peaceful = self.shared.difficulty() == PEACEFUL;
        let stopped = self.with_raid(level, id, |raid, out| {
            let old_active = raid.active;
            raid.active = active;
            if peaceful {
                raid.stop(out);
                return true;
            }
            if old_active != active {
                raid.bar.set_visible(active, out);
            }
            !active
        });
        if stopped {
            return;
        }
        if !is_village(&self.shared.world.levels[level], center) {
            self.move_center_to_village(level, id);
        }
        let center = self.raid_state(level, id).center;
        let in_village = is_village(&self.shared.world.levels[level], center);
        let timed_out = self.with_raid(level, id, |raid, out| {
            if !in_village {
                if raid.groups_spawned > 0 {
                    raid.status = Status::Loss;
                } else {
                    raid.stop(out);
                }
            }
            raid.ticks_active += 1;
            if raid.ticks_active >= RAID_TIMEOUT_TICKS {
                raid.stop(out);
                return true;
            }
            false
        });
        if timed_out {
            return;
        }
        let alive = self.raid_state(level, id).raiders_alive();
        if alive == 0
            && self.raid_state(level, id).has_more_waves()
            && self.count_down_to_wave(level, id)
        {
            return;
        }
        if self.raid_state(level, id).ticks_active % UPDATE_INTERVAL == 0 {
            self.update_raid_players(level, id);
            self.update_raiders(level, id);
            let title = if alive > 0 && alive <= crate::world::raids::LOW_MOB_THRESHOLD {
                Title::Remaining(alive as i32)
            } else {
                Title::Raid
            };
            self.with_raid(level, id, |raid, out| raid.bar.set_title(title, out));
        }
        self.spawn_due_groups(level, id);
        if self.raid_state(level, id).started
            && !self.raid_state(level, id).has_more_waves()
            && alive == 0
        {
            self.count_down_to_victory(level, id);
        }
        self.shared.world.levels[level].raids.set_dirty();
    }

    fn count_down_to_wave(&mut self, level: usize, id: i32) -> bool {
        let raid = self.raid_state(level, id);
        if raid.cooldown_ticks <= 0 {
            if raid.cooldown_ticks == 0 && raid.groups_spawned > 0 {
                self.with_raid(level, id, |raid, out| {
                    raid.cooldown_ticks = PRE_RAID_TICKS;
                    raid.bar.set_title(Title::Raid, out);
                });
                return true;
            }
            return false;
        }
        let cached = raid.wave_spawn_pos;
        let mut search = cached.is_none() && raid.cooldown_ticks % SEARCH_INTERVAL == 0;
        if let Some([x, _, z]) = cached
            && !self.shared.world.levels[level]
                .chunk_map
                .can_position_tick((x >> 4, z >> 4))
        {
            search = true;
        }
        if search {
            let found = self.find_raid_spawn(level, id, WAVE_SEARCH_TRIES);
            self.with_raid(level, id, |raid, _| raid.wave_spawn_pos = found);
        }
        let cooldown = self.raid_state(level, id).cooldown_ticks;
        if cooldown == PRE_RAID_TICKS || cooldown % PLAYER_UPDATE == 0 {
            self.update_raid_players(level, id);
        }
        self.with_raid(level, id, |raid, out| {
            raid.cooldown_ticks -= 1;
            let progress = crate::world::raids::clamp_progress(
                (PRE_RAID_TICKS - raid.cooldown_ticks) as f32 / PRE_RAID_TICKS as f32,
            );
            raid.bar.set_progress(progress, out);
        });
        false
    }

    fn spawn_due_groups(&mut self, level: usize, id: i32) {
        let mut sound_played = false;
        let mut attempt = 0;
        while self.raid_state(level, id).should_spawn_group() {
            let spawn = match self.raid_state(level, id).wave_spawn_pos {
                Some(cached) => Some(cached),
                None => self.find_raid_spawn(level, id, SPAWN_SEARCH_TRIES),
            };
            match spawn {
                Some(pos) => {
                    self.with_raid(level, id, |raid, _| raid.started = true);
                    self.deliver_raid_packets(level);
                    self.spawn_raid_group(level, id, pos);
                    if !sound_played {
                        self.play_raid_horn(level, id, pos);
                        sound_played = true;
                    }
                }
                None => attempt += 1,
            }
            if attempt > SPAWN_ATTEMPTS {
                self.with_raid(level, id, |raid, out| raid.stop(out));
                break;
            }
        }
    }

    fn tick_celebration(&mut self, level: usize, id: i32) {
        let ticks = self.with_raid(level, id, |raid, out| {
            raid.celebration_ticks += 1;
            if raid.celebration_ticks >= MAX_CELEBRATION_TICKS {
                raid.stop(out);
            }
            raid.celebration_ticks
        });
        if ticks >= MAX_CELEBRATION_TICKS || ticks % CELEBRATION_UPDATE != 0 {
            return;
        }
        self.update_raid_players(level, id);
        self.with_raid(level, id, |raid, out| {
            raid.bar.set_visible(true, out);
            if raid.is_victory() {
                raid.bar.set_progress(0.0, out);
                raid.bar.set_title(Title::Victory, out);
            } else {
                raid.bar.set_title(Title::Defeat, out);
            }
        });
    }

    fn move_center_to_village(&mut self, level: usize, id: i32) {
        let center = self.raid_state(level, id).center;
        let [sx, sy, sz] = center.map(|axis| axis >> 4);
        let at = &self.shared.world.levels[level];
        let mut closest: Option<([i32; 3], f64)> = None;
        for z in sz - SECTION_RADIUS..=sz + SECTION_RADIUS {
            for y in sy - SECTION_RADIUS..=sy + SECTION_RADIUS {
                for x in sx - SECTION_RADIUS..=sx + SECTION_RADIUS {
                    let section_center = [x, y, z].map(|axis| (axis << 4) + SECTION_CENTER);
                    if !is_village(at, section_center) {
                        continue;
                    }
                    let distance = crate::world::raids::dist_sqr(section_center, center);
                    if closest.is_none_or(|(_, best)| distance < best) {
                        closest = Some((section_center, distance));
                    }
                }
            }
        }
        if let Some((moved, _)) = closest {
            self.with_raid(level, id, |raid, _| raid.center = moved);
        }
    }
}
