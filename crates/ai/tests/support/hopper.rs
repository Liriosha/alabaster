use calcite_ai::{AvoiderView, Combatant, HopperView, Hops, Threats};
use calcite_random::RandomSource;

use super::bits;
use super::world::{BLOCK_CLIENTS, GRASS_EVENT, World, bits64, pig_box};

const PLAYER_HALF_WIDTH: f64 = 0.3;
const PLAYER_HEIGHT: f64 = 1.8;
const RIPE: i32 = 7;

fn overlaps(low: [f64; 3], high: [f64; 3], min: [f64; 3], max: [f64; 3]) -> bool {
    (0..3).all(|axis| low[axis] < max[axis] && high[axis] > min[axis])
}

impl AvoiderView for World {
    fn avoidable(&self, threats: Threats, inflate: [f64; 3]) -> Vec<Combatant> {
        let (low, high) = pig_box(self.body.position);
        let low = [0, 1, 2].map(|axis| low[axis] - inflate[axis]);
        let high = [0, 1, 2].map(|axis| high[axis] + inflate[axis]);
        if threats == Threats::Monsters && self.hunt.grove.on {
            let monsters = self
                .hunt
                .monsters
                .iter()
                .filter(|monster| monster.enemy && monster.intersects(low, high));
            return monsters.map(super::snow::Monster::combatant).collect();
        }
        if threats != Threats::Players {
            return Vec::new();
        }
        self.players
            .iter()
            .filter(|player| {
                let [x, y, z] = player.position;
                let min = [x - PLAYER_HALF_WIDTH, y, z - PLAYER_HALF_WIDTH];
                let max = [
                    x + PLAYER_HALF_WIDTH,
                    y + PLAYER_HEIGHT,
                    z + PLAYER_HALF_WIDTH,
                ];
                overlaps(low, high, min, max)
            })
            .map(|player| Combatant::of_player(&player.glimpse()))
            .collect()
    }

    fn create_path_to_point(&mut self, target: [f64; 3], accuracy: i32) -> bool {
        let found = self.script.next_int_bounded(5) != 0;
        let [x, y, z] = target.map(|axis| axis.floor() as i32);
        self.events
            .push(format!("createPath {x} {y} {z} {accuracy} {found}"));
        if found {
            self.target = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        }
        self.hunt.created = found;
        found
    }

    fn set_navigation_speed(&mut self, speed: f64) {
        self.events.push(format!("speed {}", bits64(speed)));
        self.speed = speed;
    }
}

impl HopperView for World {
    fn hops(&mut self) -> &mut Hops {
        &mut self.hops
    }

    fn hops_ref(&self) -> &Hops {
        &self.hops
    }

    fn jumping(&self) -> bool {
        self.body.jumping
    }

    fn next_path_position(&self) -> Option<[f64; 3]> {
        None
    }

    fn jump_sound(&mut self) {
        let random = &mut self.random;
        let pitch = ((random.next_float() - random.next_float()) * 0.2 + 1.0) * 0.8;
        self.events.push(format!("sound {}", bits(pitch)));
    }

    fn mob_griefing(&self) -> bool {
        true
    }

    fn supports_crops(&self, block: [i32; 3]) -> bool {
        self.farmland(block)
    }

    fn carrot_age(&self, block: [i32; 3]) -> Option<i32> {
        self.carrots(block)
    }

    fn ripe_carrot(&self, block: [i32; 3]) -> bool {
        self.carrots(block).is_some_and(|age| age >= RIPE)
    }

    fn raid_carrot(&mut self, [x, y, z]: [i32; 3], age: i32) {
        self.events
            .push(format!("setBlock {x} {y} {z} {BLOCK_CLIENTS}"));
        if age == 0 {
            self.placed.insert([x, y, z], None);
            return;
        }
        self.placed.insert([x, y, z], Some(age - 1));
        self.events
            .push(format!("levelEvent {GRASS_EVENT} {x} {y} {z}"));
    }
}
