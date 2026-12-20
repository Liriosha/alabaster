use calcite_ai::{PatrollerView, RaiderView, WitchView};
use calcite_world::HeightmapKind;

use super::super::MobKind;
use super::super::monster;
use super::super::poi_seer::HOME_POI;
use super::super::view::MobCtx;
use super::super::voice::{Voicing, sound_effect};
use super::Raider;
use super::gear::is_ominous_banner;
use super::raid::raider_of;
use crate::game::entities::data::SILENT;
use crate::game::entities::entity::Behavior;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::raids::RaidEvent;
use crate::game::spawning::is_village;
use crate::world::Level;
use crate::world::raids::Raid;
use calcite_ai::{CombatView, MobView};
use calcite_data::entity_data_ids::RAIDER_IS_CELEBRATING;
use calcite_protocol::play::EntityValue;
use calcite_world::Occupancy;

const COMPANION_RANGE: f64 = 16.0;
const BANNER_HEIGHT: f64 = 8.0;
const VOLUME: f32 = 1.0;
const ADULT_PITCH: f32 = 1.0;
const RECRUIT_RANGE: f64 = 16.0;
const MAX_NO_ACTION_TIME: i32 = 2400;

pub type RaiderCtx<'a> = Option<&'a mut Raider>;

pub fn current_raid<'a>(raider: &Raider, level: &'a Level) -> Option<&'a Raid> {
    let id = raider.raid.filter(|_| !raider.raid_ended)?;
    level.raids.get(id)
}

pub fn has_active_raid(raider: &Raider, level: &Level) -> bool {
    current_raid(raider, level).is_some_and(|raid| raid.active)
}

fn can_join_raid(entity: &Entity) -> bool {
    super::super::tick::alive(entity)
        && raider_of(entity).is_some_and(|raider| raider.can_join_raid)
        && super::super::state(entity)
            .is_some_and(|mob| mob.living.no_action_time <= MAX_NO_ACTION_TIME)
}

impl MobCtx<'_> {
    fn raider(&self) -> &Raider {
        self.raider.as_deref().expect("only raiders ask as raiders")
    }

    fn raider_mut(&mut self) -> &mut Raider {
        self.raider
            .as_deref_mut()
            .expect("only raiders ask as raiders")
    }
}

impl MobCtx<'_> {
    fn level(&self) -> &Level {
        &self.me.world.levels[self.me.level]
    }

    fn current_raid(&self) -> Option<&Raid> {
        current_raid(self.raider(), self.level())
    }
}

impl RaiderView for MobCtx<'_> {
    fn has_active_raid(&self) -> bool {
        has_active_raid(self.raider(), self.level())
    }

    fn raid_over(&self) -> bool {
        self.current_raid().is_some_and(Raid::is_over)
    }

    fn raid_center(&self) -> Option<[i32; 3]> {
        self.current_raid().map(|raid| raid.center)
    }

    fn in_village(&self, block: [i32; 3]) -> bool {
        is_village(self.level(), block)
    }

    fn recruit_nearby_raiders(&mut self) {
        let Some(raid) = self.raider().raid else {
            return;
        };
        let Some(wave) = self
            .current_raid()
            .filter(|found| found.active)
            .map(|found| found.groups_spawned)
        else {
            return;
        };
        let area = self.nearby_box([RECRUIT_RANGE; 3]);
        let level = self.level();
        let raiders: Vec<i32> = self
            .store
            .search(&area)
            .into_iter()
            .filter(|&id| id != self.id)
            .filter(|&id| {
                self.store.get(id).is_some_and(|entity| {
                    raider_of(entity).is_some_and(|raider| !has_active_raid(raider, level))
                        && can_join_raid(entity)
                })
            })
            .collect();
        if !raiders.is_empty() {
            self.effects.push(Effect::RaidEvent(RaidEvent::Recruit {
                raid,
                wave,
                raiders,
            }));
        }
    }

    fn cannot_pick_up_banner(&self) -> bool {
        let raider = self.raider();
        let Some(raid) = self.current_raid().filter(|raid| raid.active) else {
            return true;
        };
        if raid.is_over()
            || !raider.can_be_leader()
            || is_ominous_banner(self.equipment.get(calcite_items::EquipmentSlot::Head))
        {
            return true;
        }
        raid.leader(raider.wave).is_some_and(|leader| {
            self.store
                .get(leader)
                .is_some_and(super::super::tick::alive)
        })
    }

    fn raid_banners(&self) -> Vec<i32> {
        let range = self.follow_range();
        let area = self.nearby_box([range, BANNER_HEIGHT, range]);
        self.store
            .search(&area)
            .into_iter()
            .filter(|&id| {
                self.store
                    .get(id)
                    .is_some_and(|entity| match &entity.behavior {
                        Behavior::Item(item) => {
                            !entity.removed
                                && item.pickup_delay == 0
                                && is_ominous_banner(Some(&item.stack))
                                && entity.bounding_box().intersects(&area)
                        }
                        _ => false,
                    })
            })
            .collect()
    }

    fn create_path_to_item(&mut self, item: i32) -> bool {
        let Some(block) = self
            .store
            .get(item)
            .map(|entity| entity.body.block_position())
        else {
            return false;
        };
        let created = self.navigate(|path, view, cache, walker| {
            path.create_path_to_entity(view, Some(cache), walker, block, 1)
        });
        let reaches = created.as_ref().is_some_and(|path| path.can_reach());
        self.navigation.created = created.filter(|_| reaches);
        reaches
    }

    fn follow_banner_path(&mut self, speed: f64) {
        let created = self.navigation.created.take();
        self.navigate(|path, view, _, walker| path.move_to_keeping(view, walker, created, speed));
    }

    fn banner_path_done(&self) -> bool {
        match self.reins.as_deref() {
            Some(reins) if self.keeps_own_navigation => reins.navigation.path.kept_path_done(),
            _ => self.navigation.path.kept_path_done(),
        }
    }

    fn item_present(&self, item: i32) -> bool {
        self.store.get(item).is_some_and(|entity| !entity.removed)
    }

    fn item_within(&self, item: i32, distance: f64) -> bool {
        self.store
            .get(item)
            .is_some_and(|entity| self.distance_to_sqr(entity.body.position) < distance * distance)
    }

    fn pick_up_banner(&mut self, item: i32) {
        self.effects.push(Effect::PickUpBanner(item));
    }

    fn raid_lost(&self) -> bool {
        self.raider()
            .raid
            .and_then(|raid| self.level().raids.get(raid))
            .is_some_and(Raid::is_loss)
    }

    fn raider_alive(&self) -> bool {
        super::super::health(self.data) > 0.0
    }

    fn set_celebrating(&mut self, celebrating: bool) {
        self.synched
            .push((RAIDER_IS_CELEBRATING, EntityValue::Bool(celebrating)));
    }

    fn muted(&self) -> bool {
        self.data.boolean(SILENT)
    }

    fn riding_vehicle(&self) -> bool {
        self.vehicle.is_some()
    }

    fn play_celebrate_sound(&mut self) {
        let sound = self.raider().celebrate_sound();
        let voicing = Voicing {
            volume: VOLUME,
            baby: false,
            pitch: ADULT_PITCH,
            source: monster::HOSTILE,
            pitch_scale: 1.0,
        };
        let position = self.me.body.position;
        self.effects.extend(sound_effect(
            self.data,
            self.random,
            position,
            sound,
            &voicing,
        ));
    }

    fn random_home(&mut self, radius: i32, visited: &[[i32; 3]]) -> Option<[i32; 3]> {
        let center = self.me.body.block_position();
        let level = &self.me.world.levels[self.me.level];
        level.poi.borrow_mut().random(
            &|kind| kind == *HOME_POI,
            |pos| !visited.contains(&pos),
            Occupancy::Any,
            center,
            radius,
            self.random,
        )
    }

    fn bb_width(&self) -> f32 {
        self.me.size.width
    }
}

impl WitchView for MobCtx<'_> {
    fn heal_cooldown(&self) -> i32 {
        self.raider().witch().map_or(0, |witch| witch.heal_cooldown)
    }

    fn set_heal_cooldown(&mut self, ticks: i32) {
        if let Some(witch) = self.raider_mut().witch_mut() {
            witch.heal_cooldown = ticks;
        }
    }

    fn may_attack_players(&self) -> bool {
        self.raider()
            .witch()
            .is_some_and(|witch| witch.may_attack_players)
    }
}

impl PatrollerView for MobCtx<'_> {
    fn patrolling(&self) -> bool {
        self.raider().patrol.patrolling
    }

    fn set_patrolling(&mut self, patrolling: bool) {
        self.raider_mut().patrol.patrolling = patrolling;
    }

    fn patrol_leader(&self) -> bool {
        self.raider().patrol.leader
    }

    fn patrol_target(&self) -> Option<[i32; 3]> {
        self.raider().patrol.target
    }

    fn set_patrol_target(&mut self, target: [i32; 3]) {
        self.raider_mut().patrol.set_target(target);
    }

    fn patrol_companions(&self) -> Vec<i32> {
        let area = self.nearby_box([COMPANION_RANGE; 3]);
        self.store
            .search(&area)
            .into_iter()
            .filter(|&id| {
                self.store
                    .get(id)
                    .and_then(raider_of)
                    .is_some_and(|raider| !has_active_raid(raider, self.level()))
            })
            .collect()
    }

    fn set_companion_patrol_target(&mut self, companion: i32, target: [i32; 3]) {
        self.effects.push(Effect::PatrolTarget(companion, target));
    }

    fn motion_blocking_top(&self, [x, _, z]: [i32; 3]) -> [i32; 3] {
        [
            x,
            self.me.world.levels[self.me.level].height(HeightmapKind::MotionBlockingNoLeaves, x, z),
            z,
        ]
    }
}

pub fn set_patrol_target(entity: &mut Entity, target: [i32; 3]) {
    if let MobKind::Raider(raider) = &mut super::super::mob_mut(&mut entity.behavior).kind {
        raider.patrol.set_target(target);
    }
}
