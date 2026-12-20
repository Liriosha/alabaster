use calcite_ai::{Combatant, Controlled, Glimpse, MobView, RangedAttackMob};
use calcite_random::RandomSource;

use super::bits;
use super::world::{World, bits64};

pub const ENEMY: &str = "Enemy";
pub const RAIDER: &str = "Raider";
const WITCH_EYE: f32 = 1.62;
const ZOMBIE_SIZE: [f32; 2] = [0.6, 1.95];
const ZOMBIE_EYE: f32 = 1.74;
const PIG_SIZE: [f32; 2] = [0.9, 0.9];
const PIG_EYE: f32 = 0.765;
const DISCRETE_VISIBILITY: f64 = 0.8;
const INVISIBLE_VISIBILITY: f64 = 0.7;
const MIN_COVER: f32 = 0.1;
const MAX_VISIBILITY: f64 = 10.0;
const AIM_DROP: f32 = 1.1;
const ARC: f32 = 0.2;
const THROW_DROP: f32 = 0.1;
const THROW_POWER: f32 = 1.6;
const NEAR: f64 = 1.0e-5f32 as f64;

pub struct Monster {
    pub id: i32,
    pub position: [f64; 3],
    pub alive: bool,
    pub invisible: bool,
    pub crouching: bool,
    pub enemy: bool,
    pub raider: bool,
}

impl Monster {
    pub fn zombie(id: i32, position: [f64; 3]) -> Monster {
        Monster {
            id,
            position,
            alive: true,
            invisible: false,
            crouching: false,
            enemy: true,
            raider: false,
        }
    }

    pub fn pig(id: i32, position: [f64; 3]) -> Monster {
        Monster {
            enemy: false,
            ..Monster::zombie(id, position)
        }
    }

    pub fn witch(id: i32, position: [f64; 3]) -> Monster {
        Monster {
            raider: true,
            ..Monster::zombie(id, position)
        }
    }

    fn size(&self) -> [f32; 2] {
        if self.enemy { ZOMBIE_SIZE } else { PIG_SIZE }
    }

    pub fn glimpse(&self) -> Glimpse {
        let eye = if self.raider {
            WITCH_EYE
        } else if self.enemy {
            ZOMBIE_EYE
        } else {
            PIG_EYE
        };
        Glimpse {
            id: self.id,
            position: self.position,
            eye_y: self.position[1] + f64::from(eye),
            rotation: [0.0; 2],
            alive: self.alive,
            size: self.size(),
        }
    }

    fn visibility(&self) -> f64 {
        let mut visibility = 1.0;
        if self.crouching {
            visibility *= DISCRETE_VISIBILITY;
        }
        if self.invisible {
            visibility *= INVISIBLE_VISIBILITY * f64::from(MIN_COVER);
        }
        visibility.clamp(0.0, MAX_VISIBILITY)
    }

    pub fn combatant(&self) -> Combatant {
        Combatant {
            glimpse: self.glimpse(),
            seen_by_anyone: self.alive,
            seen_as_enemy: self.alive,
            visibility: self.visibility(),
            player: false,
            creative_or_spectator: false,
            baby: false,
            in_water: false,
            tame: false,
        }
    }

    pub fn intersects(&self, low: [f64; 3], high: [f64; 3]) -> bool {
        let [width, height] = self.size().map(f64::from);
        let [x, y, z] = self.position;
        let min = [x - width / 2.0, y, z - width / 2.0];
        let max = [x + width / 2.0, y + height, z + width / 2.0];
        (0..3).all(|axis| low[axis] < max[axis] && high[axis] > min[axis])
    }
}

impl World {
    pub fn monster(&self, id: i32) -> Option<&Monster> {
        self.hunt.monsters.iter().find(|monster| monster.id == id)
    }

    pub fn enemies_near(&self, class: &str, inflate: f64) -> Vec<Combatant> {
        let [x, y, z] = self.body.position;
        let half = f64::from(self.body.width / 2.0);
        let height = f64::from(self.body.height);
        let low = [x - half - inflate, y - inflate, z - half - inflate];
        let high = [x + half + inflate, y + height + inflate, z + half + inflate];
        self.hunt
            .monsters
            .iter()
            .filter(|monster| {
                (class == ENEMY && monster.enemy || class == RAIDER && monster.raider)
                    && monster.intersects(low, high)
            })
            .map(Monster::combatant)
            .collect()
    }

    fn throw_snowball(&mut self, target: &Glimpse) {
        let [x, _, z] = self.body.position;
        let xd = target.position[0] - x;
        let yd = target.eye_y - f64::from(AIM_DROP);
        let zd = target.position[2] - z;
        let yo = (xd * xd + zd * zd).sqrt() * f64::from(ARC);
        let projectile_y = self.body.eye_y() - f64::from(THROW_DROP);
        let direction = [xd, yd + yo - projectile_y, zd];
        let length = direction.iter().map(|axis| axis * axis).sum::<f64>().sqrt();
        let normal = if length < NEAR {
            [0.0; 3]
        } else {
            direction.map(|axis| axis / length)
        };
        let [dx, dy, dz] = normal.map(|axis| (axis + 0.0) * f64::from(THROW_POWER));
        self.events.push(format!(
            "spawn {} {} {}",
            bits64(dx),
            bits64(dy),
            bits64(dz)
        ));
        let pitch = 0.4 / (self.random.next_float() * 0.4 + 0.8);
        self.events.push(format!("sound {}", bits(pitch)));
    }
}

impl RangedAttackMob for World {
    fn perform_ranged_attack(&mut self, target: i32, power: f32) {
        if !self.hunt.snowballs {
            self.events.push(format!("shoot {target} {}", bits(power)));
            return;
        }
        if let Some(glimpse) = self.glimpse(target) {
            self.throw_snowball(&glimpse);
        }
    }
}
