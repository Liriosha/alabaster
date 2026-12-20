use calcite_random::RandomSource;

use super::random_pos::pos_towards;
use super::target::{NearestAttackableTargetGoal, Selector};
use crate::combat::{CombatView, Prey};
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::selector::{Goal, reduced_tick_delay};

const HEAL_RANDOM_INTERVAL: i32 = 500;
const HEAL_COOLDOWN: i32 = 200;
const RECRUITMENT_DELAY: i32 = 20;
const RAID_HORIZONTAL: i32 = 15;
const RAID_VERTICAL: i32 = 4;
const RAID_SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;
const RAID_SPEED: f64 = 1.0;
const CENTER: f64 = 0.5;
const BANNER_RETRY: i64 = 600;
const BANNER_SPEED: f64 = 1.15;
const BANNER_REACH: f64 = 1.414;
const CELEBRATE_SOUND_CHANCE: i32 = 100;
const CELEBRATE_JUMP_CHANCE: i32 = 50;
const HOME_RADIUS: i32 = 48;
const VISITED_LIMIT: usize = 2;
const NEAR_HORIZONTAL: i32 = 16;
const FAR_HORIZONTAL: i32 = 8;
const TOWARDS_VERTICAL: i32 = 7;
const NARROW_SPREAD: f64 = (std::f64::consts::PI / 10.0) as f32 as f64;

pub trait RaiderView: CombatView {
    fn has_active_raid(&self) -> bool;

    fn raid_over(&self) -> bool;

    fn raid_center(&self) -> Option<[i32; 3]>;

    fn in_village(&self, block: [i32; 3]) -> bool;

    fn recruit_nearby_raiders(&mut self);

    fn cannot_pick_up_banner(&self) -> bool;

    fn raid_banners(&self) -> Vec<i32>;

    fn create_path_to_item(&mut self, item: i32) -> bool;

    fn follow_banner_path(&mut self, speed: f64);

    fn banner_path_done(&self) -> bool;

    fn item_present(&self, item: i32) -> bool;

    fn item_within(&self, item: i32, distance: f64) -> bool;

    fn pick_up_banner(&mut self, item: i32);

    fn raid_lost(&self) -> bool;

    fn raider_alive(&self) -> bool;

    fn set_celebrating(&mut self, celebrating: bool);

    fn muted(&self) -> bool;

    fn riding_vehicle(&self) -> bool;

    fn play_celebrate_sound(&mut self);

    fn random_home(&mut self, radius: i32, visited: &[[i32; 3]]) -> Option<[i32; 3]>;

    fn bb_width(&self) -> f32;
}

pub trait WitchView: RaiderView {
    fn heal_cooldown(&self) -> i32;

    fn set_heal_cooldown(&mut self, ticks: i32);

    fn may_attack_players(&self) -> bool;
}

pub struct NearestHealableRaiderTargetGoal {
    nearest: NearestAttackableTargetGoal,
}

impl NearestHealableRaiderTargetGoal {
    pub fn new(
        prey: Prey,
        must_see: bool,
        selector: Option<Selector>,
    ) -> NearestHealableRaiderTargetGoal {
        NearestHealableRaiderTargetGoal {
            nearest: NearestAttackableTargetGoal::with(
                prey,
                HEAL_RANDOM_INTERVAL,
                must_see,
                selector,
            ),
        }
    }

    pub fn sparing(self, class: &'static str) -> NearestHealableRaiderTargetGoal {
        NearestHealableRaiderTargetGoal {
            nearest: self.nearest.sparing(class),
        }
    }
}

impl<C: WitchView> Goal<C> for NearestHealableRaiderTargetGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.heal_cooldown() > 0 || !mob.random().next_boolean() || !mob.has_active_raid() {
            return false;
        }
        self.nearest.find_target(mob);
        self.nearest.target.is_some()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.nearest, mob)
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_heal_cooldown(reduced_tick_delay(HEAL_COOLDOWN));
        Goal::<C>::start(&mut self.nearest, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.nearest, mob);
    }
}

pub struct NearestAttackableWitchTargetGoal {
    nearest: NearestAttackableTargetGoal,
}

impl NearestAttackableWitchTargetGoal {
    pub fn new(
        prey: Prey,
        random_interval: i32,
        must_see: bool,
        selector: Option<Selector>,
    ) -> NearestAttackableWitchTargetGoal {
        NearestAttackableWitchTargetGoal {
            nearest: NearestAttackableTargetGoal::with(prey, random_interval, must_see, selector),
        }
    }
}

impl<C: WitchView> Goal<C> for NearestAttackableWitchTargetGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.may_attack_players() && Goal::<C>::can_use(&mut self.nearest, mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.nearest, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.nearest, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.nearest, mob);
    }
}

#[derive(Default)]
pub struct PathfindToRaidGoal {
    recruitment_tick: i32,
}

impl PathfindToRaidGoal {
    fn raid_ongoing<C: RaiderView>(mob: &C) -> bool {
        mob.has_active_raid() && !mob.raid_over() && !mob.in_village(mob.body().block_position())
    }
}

impl<C: RaiderView> Goal<C> for PathfindToRaidGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.target().is_none()
            && !mob.has_controlling_passenger()
            && PathfindToRaidGoal::raid_ongoing(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        PathfindToRaidGoal::raid_ongoing(mob)
    }

    fn tick(&mut self, mob: &mut C) {
        if !mob.has_active_raid() {
            return;
        }
        if mob.tick_count() > self.recruitment_tick {
            self.recruitment_tick = mob.tick_count() + RECRUITMENT_DELAY;
            mob.recruit_nearby_raiders();
        }
        if !mob.navigation_done() {
            return;
        }
        let Some([x, y, z]) = mob.raid_center() else {
            return;
        };
        let towards = [f64::from(x) + CENTER, f64::from(y), f64::from(z) + CENTER];
        if let Some(wanted) = pos_towards(mob, RAID_HORIZONTAL, RAID_VERTICAL, towards, RAID_SPREAD)
        {
            mob.move_to(wanted, RAID_SPEED);
        }
    }
}

#[derive(Default)]
pub struct ObtainRaidLeaderBannerGoal {
    unreachable: Vec<(i32, i64)>,
    pursued: Option<i32>,
}

impl<C: RaiderView> Goal<C> for ObtainRaidLeaderBannerGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if mob.cannot_pick_up_banner() {
            return false;
        }
        let now = mob.game_time();
        let mut kept = Vec::new();
        for banner in mob.raid_banners() {
            let until = self
                .unreachable
                .iter()
                .find(|(id, _)| *id == banner)
                .map_or(i64::MIN, |(_, until)| *until);
            if now < until {
                kept.push((banner, until));
                continue;
            }
            if mob.create_path_to_item(banner) {
                self.pursued = Some(banner);
                return true;
            }
            kept.push((banner, now + BANNER_RETRY));
        }
        self.unreachable = kept;
        false
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        let Some(banner) = self.pursued else {
            return false;
        };
        mob.item_present(banner) && !mob.banner_path_done() && !mob.cannot_pick_up_banner()
    }

    fn start(&mut self, mob: &mut C) {
        mob.follow_banner_path(BANNER_SPEED);
    }

    fn stop(&mut self, _mob: &mut C) {
        self.pursued = None;
    }

    fn tick(&mut self, mob: &mut C) {
        if let Some(banner) = self.pursued
            && mob.item_within(banner, BANNER_REACH)
        {
            mob.pick_up_banner(banner);
        }
    }
}

pub struct RaiderMoveThroughVillageGoal {
    speed_modifier: f64,
    distance_to_poi: i32,
    poi: [i32; 3],
    visited: Vec<[i32; 3]>,
    stuck: bool,
}

impl RaiderMoveThroughVillageGoal {
    pub fn new(speed_modifier: f64, distance_to_poi: i32) -> RaiderMoveThroughVillageGoal {
        RaiderMoveThroughVillageGoal {
            speed_modifier,
            distance_to_poi,
            poi: [0; 3],
            visited: Vec::new(),
            stuck: false,
        }
    }

    fn poi_within<C: RaiderView>(&self, mob: &C, distance: f64) -> bool {
        let [x, y, z] = self.poi;
        mob.distance_to_sqr([
            f64::from(x) + CENTER,
            f64::from(y) + CENTER,
            f64::from(z) + CENTER,
        ]) < distance * distance
    }
}

impl<C: RaiderView> Goal<C> for RaiderMoveThroughVillageGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if self.visited.len() > VISITED_LIMIT {
            self.visited.remove(0);
        }
        if !mob.has_active_raid() || mob.raid_over() {
            return false;
        }
        let Some(poi) = mob.random_home(HOME_RADIUS, &self.visited) else {
            return false;
        };
        self.poi = poi;
        mob.target().is_none()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !mob.navigation_done()
            && mob.target().is_none()
            && !self.poi_within(
                mob,
                f64::from(mob.bb_width()) + f64::from(self.distance_to_poi),
            )
            && !self.stuck
    }

    fn stop(&mut self, mob: &mut C) {
        if self.poi_within(mob, f64::from(self.distance_to_poi)) {
            self.visited.push(self.poi);
        }
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_no_action_time(0);
        mob.move_to(self.poi.map(f64::from), self.speed_modifier);
        self.stuck = false;
    }

    fn tick(&mut self, mob: &mut C) {
        if !mob.navigation_done() {
            return;
        }
        let [x, y, z] = self.poi;
        let towards = [f64::from(x) + CENTER, f64::from(y), f64::from(z) + CENTER];
        let next = pos_towards(
            mob,
            NEAR_HORIZONTAL,
            TOWARDS_VERTICAL,
            towards,
            NARROW_SPREAD,
        )
        .or_else(|| pos_towards(mob, FAR_HORIZONTAL, TOWARDS_VERTICAL, towards, RAID_SPREAD));
        match next {
            Some(next) => {
                mob.move_to(next, self.speed_modifier);
            }
            None => self.stuck = true,
        }
    }
}

#[derive(Default)]
pub struct RaiderCelebrationGoal;

impl<C: RaiderView> Goal<C> for RaiderCelebrationGoal {
    fn debug_name(&self) -> &'static str {
        "RaiderCelebration"
    }

    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.raider_alive() && mob.target().is_none() && mob.raid_lost()
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_celebrating(true);
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_celebrating(false);
    }

    fn tick(&mut self, mob: &mut C) {
        if !mob.muted()
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(CELEBRATE_SOUND_CHANCE))
                == 0
        {
            mob.play_celebrate_sound();
        }
        if !mob.riding_vehicle()
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(CELEBRATE_JUMP_CHANCE))
                == 0
        {
            mob.controls().jump.jump();
        }
    }
}
