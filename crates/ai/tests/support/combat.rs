use calcite_ai::{
    BlockRemoverView, CombatView, Combatant, DoorBreakerView, DoorView, MobView, valid_target,
};
use calcite_random::RandomSource;

use super::world::{World, bits64};

const FOLLOW_RANGE: f64 = 35.0;
const MELEE_RANGE_SQUARED: f64 = 4.0;
const PATH_ODDS: i32 = 4;

impl CombatView for World {
    fn target_unchecked(&self) -> Option<i32> {
        self.hunt.target
    }

    fn set_target(&mut self, target: Option<i32>) {
        self.hunt.target = valid_target(self, target);
        if target.is_none() {
            self.hunt.skulk.calm();
        }
    }

    fn combatant(&self, id: i32) -> Option<Combatant> {
        if let Some(monster) = self.monster(id) {
            return Some(monster.combatant());
        }
        if let Some(player) = self.players.iter().find(|player| player.id == id) {
            let mut glimpse = player.glimpse();
            glimpse.in_water = self.hunt.reef.wet.contains(&id);
            return Some(Combatant::of_player(&glimpse));
        }
        if self.thinking.pond.on {
            self.pig_combatant(id)
        } else {
            None
        }
    }

    fn combatants_of(&self, kinds: &'static [&'static str], inflate: f64) -> Vec<Combatant> {
        if self.hunt.skulk.on && kinds.contains(&super::fox::CHICKEN) {
            self.prey_near(inflate)
        } else {
            Vec::new()
        }
    }

    fn combatants_of_class(&self, class: &'static str, inflate: f64) -> Vec<Combatant> {
        self.enemies_near(class, inflate)
    }

    fn attackable_living_except(&self, _tag: &'static str, _inflate: f64) -> Vec<Combatant> {
        Vec::new()
    }

    fn peaceful(&self) -> bool {
        self.hunt.peaceful
    }

    fn allied(&self, target: i32) -> bool {
        self.hunt.den.owns(target)
    }

    fn same_team(&self, _target: i32) -> bool {
        false
    }

    fn follow_range(&self) -> f64 {
        self.hunt.follow_range.unwrap_or(FOLLOW_RANGE)
    }

    fn last_hurt_by_mob(&self) -> Option<(i32, i32)> {
        self.hunt.last_hurt_by
    }

    fn universal_anger(&self) -> bool {
        self.hunt.universal_anger
    }

    fn game_time(&self) -> i64 {
        self.hunt.game_time
    }

    fn set_aggressive(&mut self, aggressive: bool) {
        self.events.push(format!("aggressive {aggressive}"));
    }

    fn create_path_to(&mut self, target: i32) -> bool {
        let found = self.script.next_int_bounded(PATH_ODDS) != 0;
        self.events.push(format!("createPath {target} 0 {found}"));
        if let Some(glimpse) = self.glimpse(target) {
            self.target = glimpse.position;
        }
        self.hunt.created = found;
        found
    }

    fn follow_created_path(&mut self, speed: f64) -> bool {
        let created = std::mem::take(&mut self.hunt.created);
        self.navigating = created;
        self.hunt.followed = created.then_some([0; 3]);
        self.speed = speed;
        self.events
            .push(format!("follow {created} {}", bits64(speed)));
        created
    }

    fn move_to_entity_within(&mut self, target: i32, reach: i32, speed: f64) -> bool {
        let position = self
            .glimpse(target)
            .map_or([0.0; 3], |glimpse| glimpse.position);
        let found = self.follow(position, speed);
        self.events.push(format!(
            "moveToEntity {target} {reach} {} {found}",
            bits64(speed)
        ));
        found
    }

    fn within_melee_range(&self, target: i32) -> bool {
        let Some(glimpse) = self.glimpse(target) else {
            return false;
        };
        let dx = glimpse.position[0] - self.body.position[0];
        let dz = glimpse.position[2] - self.body.position[2];
        dx * dx + dz * dz < MELEE_RANGE_SQUARED
    }

    fn swing(&mut self) {
        self.events.push("swing".to_owned());
    }

    fn hurt_target(&mut self, target: i32) {
        self.hunt.grove.bite();
        self.events.push(format!("hurt {target}"));
    }

    fn bite(&mut self, target: i32) {
        self.hurt_target(target);
        if self.hunt.skulk.on {
            self.events.push(super::fox::BITE.to_owned());
        }
    }

    fn stand(&mut self, standing: bool) {
        self.events.push(format!("standing {standing}"));
    }

    fn warn(&mut self) {
        self.events.push("warn".to_owned());
    }

    fn alert_others(&mut self, _hurt_by: i32, _area: [f64; 6], _ignored: &'static [&'static str]) {}

    fn entity_is(&self, id: i32, class: &'static str) -> bool {
        if self.hunt.reef.kin == Some(id) {
            return class == super::drowned::KIN;
        }
        self.monster(id).is_some_and(|monster| {
            monster.enemy && class == super::snow::ENEMY
                || !monster.enemy && class == super::fox::PREY_CLASS
        })
    }

    fn spares(&self, _target: &Combatant) -> bool {
        false
    }

    fn owned_by(&self, target: i32) -> bool {
        self.hunt.den.owns(target)
    }

    fn angry_at(&self, target: &Combatant) -> bool {
        self.angry_at_target(target)
    }
}

impl BlockRemoverView for World {
    fn mob_griefing(&self) -> bool {
        true
    }

    fn is_block_to_remove(&self, _block: [i32; 3]) -> bool {
        false
    }

    fn removal_targets(&self) -> impl Fn([i32; 3]) -> bool + '_ {
        |_| false
    }

    fn set_delta_y(&mut self, _y: f64) {}

    fn set_fall_distance(&mut self, _distance: f64) {}

    fn crumbs(&mut self, _block: [i32; 3], _spread: [f64; 3]) {}

    fn progress_sound(&mut self, _block: [i32; 3]) {}

    fn remove_block(&mut self, _block: [i32; 3], _poofs: Vec<[f64; 3]>) {}
}

impl DoorView for World {
    fn horizontal_collision(&self) -> bool {
        self.hunt.collision
    }

    fn path_nodes_ahead(&self) -> Option<Vec<[i32; 3]>> {
        if let Some(route) = &self.hunt.town.route {
            return self
                .navigating
                .then(|| route.iter().take(2).copied().collect());
        }
        self.hunt
            .followed
            .filter(|_| self.navigating)
            .map(|node| vec![node])
    }

    fn is_wooden_door(&self, block: [i32; 3]) -> bool {
        self.hunt.door == Some(block)
    }

    fn door_open(&self, block: [i32; 3]) -> Option<bool> {
        (self.hunt.door == Some(block)).then_some(self.hunt.door_open)
    }
}

impl DoorBreakerView for World {
    fn griefing(&self) -> bool {
        !self.hunt.no_griefing
    }

    fn difficulty(&self) -> u8 {
        if self.hunt.hard { 3 } else { 1 }
    }

    fn swinging(&self) -> bool {
        self.hunt.swinging
    }

    fn knock_on_door(&mut self, [x, y, z]: [i32; 3], swing: bool) {
        self.events.push(format!("levelEvent 1019 {x} {y} {z}"));
        if swing {
            self.events.push("swing".to_owned());
        }
    }

    fn door_progress(&mut self, [x, y, z]: [i32; 3], progress: i32) {
        self.events
            .push(format!("progress {} {x} {y} {z} {progress}", self.id));
    }

    fn break_door(&mut self, [x, y, z]: [i32; 3]) {
        if self.hunt.door == Some([x, y, z]) {
            self.hunt.door = None;
        }
        self.events.push(format!("setBlock {x} {y} {z} 3"));
        self.events.push(format!("levelEvent 1021 {x} {y} {z}"));
        self.events.push(format!("levelEvent 2001 {x} {y} {z}"));
    }
}
