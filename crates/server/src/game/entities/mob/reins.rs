use std::mem;

use calcite_ai::{MoveControl, PlayerGlimpse};
use calcite_data::{entity_is, tags};
use calcite_pathfinding::{PathNavigation, PathfindingMalus};
use calcite_random::LegacyRandom;

use super::MobState;
use super::hostile::{Hostile, creaking_home};
use super::navigation::{Navigation, Walker, footing, water_hooks};
use super::view::MobCtx;
use super::{MobKind, state, state_mut};
use crate::game::entities::Entities;
use crate::game::entities::controlling::{controlling_mob, steers};
use crate::game::entities::entity::{Behavior, Entity};

const ENTITY_TAGS: &str = "minecraft:entity_type";
const RAIDERS: &str = "minecraft:raiders";
const PATHFINDER_MOB: &str = "PathfinderMob";
const BODY_FOLLOWING_RIDERS: [&str; 2] = ["AbstractSkeleton", "Drowned"];

pub struct Reins {
    pub vehicle: i32,
    pub navigation: Navigation,
    pub movement: MoveControl,
    pub random: LegacyRandom,
    pub inherits_malus: bool,
}

pub struct ControlFlags {
    pub no_mob_controller: bool,
    pub not_in_boat: bool,
    pub gates_targets: bool,
}

pub fn control_flags(entity: &Entity, store: &Entities) -> ControlFlags {
    let controller = controlling_mob(entity, store).and_then(|id| store.get(id));
    let gates_targets = super::is_ravager(entity);
    let raider = |rider: &Entity| {
        tags()
            .get(ENTITY_TAGS, RAIDERS)
            .is_some_and(|types| types.contains(&(rider.kind as u32)))
    };
    let no_mob_controller = controller.is_none_or(|rider| gates_targets && raider(rider));
    let not_in_boat = entity
        .vehicle
        .and_then(|vehicle| store.get(vehicle))
        .is_none_or(|vehicle| !matches!(vehicle.behavior, Behavior::Boat(_)));
    ControlFlags {
        no_mob_controller,
        not_in_boat,
        gates_targets,
    }
}

pub fn vehicle_walker<'w>(
    (vehicle, mob): (&'w Entity, &'w MobState),
    navigation: &'w mut Navigation,
    movement: &'w mut MoveControl,
    random: &'w mut LegacyRandom,
    (around, difficulty): ((&Entities, &[PlayerGlimpse]), u8),
) -> (&'w mut PathNavigation, Walker<'w>) {
    let footing = footing(vehicle, mob, around, difficulty);
    let water_hooks = water_hooks(
        navigation.restored_water_malus,
        footing.on_fire,
        &footing.soaking,
    );
    let creaking_home = matches!(mob.kind, MobKind::Hostile(Hostile::Creaking(_)))
        .then(|| creaking_home(&vehicle.data))
        .flatten();
    let Navigation {
        path,
        malus,
        stands_on_lava,
        ..
    } = navigation;
    let walker = Walker {
        body: &vehicle.body,
        living: &mob.living,
        size: footing.size,
        movement,
        random,
        malus,
        passenger: footing.passenger,
        soaking: footing.soaking,
        walks_on_powder_snow: footing.walks_on_powder_snow,
        stands_on_lava: *stands_on_lava,
        max_fall_distance: footing.max_fall_distance,
        water_hooks,
        creaking_home,
    };
    (path, walker)
}

impl MobCtx<'_> {
    pub(super) fn swap_reins_movement(&mut self) {
        if let Some(reins) = self.reins.as_deref_mut() {
            mem::swap(&mut reins.movement, &mut self.controls.movement);
        }
    }

    pub(super) fn own_malus(&self) -> &PathfindingMalus {
        match self.reins.as_deref() {
            Some(reins) if !reins.inherits_malus => &reins.navigation.malus,
            _ => &self.navigation.malus,
        }
    }
}

impl Entities {
    pub fn lend_reins(&mut self, rider: i32) {
        let Some(vehicle) = self.get(rider).and_then(|entity| entity.vehicle) else {
            return;
        };
        if !self
            .get(vehicle)
            .zip(self.get(rider))
            .is_some_and(|(carrier, passenger)| steers(carrier, passenger))
        {
            return;
        }
        let Some(carrier) = self.get_mut(vehicle) else {
            return;
        };
        let inherits_malus = super::nether::is_strider(carrier);
        let random = carrier.random.clone();
        let Some(mob) = state_mut(carrier) else {
            return;
        };
        let navigation = mem::replace(&mut mob.navigation, Navigation::lent());
        let movement = mob.controls.movement;
        let Some(mob) = self.get_mut(rider).and_then(state_mut) else {
            return;
        };
        let own_navigation = mem::replace(&mut mob.navigation, navigation);
        let own_movement = mem::replace(&mut mob.controls.movement, movement);
        mob.reins = Some(Box::new(Reins {
            vehicle,
            navigation: own_navigation,
            movement: own_movement,
            random,
            inherits_malus,
        }));
    }

    pub fn return_reins(&mut self, rider: i32) {
        if self
            .get(rider)
            .and_then(state)
            .is_none_or(|mob| mob.reins.is_none())
        {
            return;
        }
        let Some(mob) = self.get_mut(rider).and_then(state_mut) else {
            return;
        };
        let Some(reins) = mob.reins.take() else {
            return;
        };
        let Reins {
            vehicle,
            navigation,
            movement,
            random,
            ..
        } = *reins;
        let navigation = mem::replace(&mut mob.navigation, navigation);
        let movement = mem::replace(&mut mob.controls.movement, movement);
        let Some(carrier) = self.get_mut(vehicle) else {
            return;
        };
        carrier.random = random;
        if let Some(mob) = state_mut(carrier) {
            mob.navigation = navigation;
            mob.controls.movement = movement;
        }
    }

    pub fn follow_controlled_vehicle(&mut self, rider: i32) {
        let Some((carrier, passenger)) = self
            .get(rider)
            .and_then(|passenger| Some((self.get(passenger.vehicle?)?, passenger)))
        else {
            return;
        };
        let follows = BODY_FOLLOWING_RIDERS
            .iter()
            .any(|class| entity_is(passenger.kind, class));
        if !follows || !entity_is(carrier.kind, PATHFINDER_MOB) || !steers(carrier, passenger) {
            return;
        }
        let Some(body) = state(carrier).map(|mob| mob.living.y_body_rot) else {
            return;
        };
        if let Some(mob) = self.get_mut(rider).and_then(state_mut) {
            mob.living.y_body_rot = body;
        }
    }
}
