use std::collections::HashSet;

use calcite_ai::brain::sensors::ItemSeer;
use calcite_ai::{
    CombatView, Combatant, Controlled, FOX_CROUCHING, FOX_DEFENDING, FOX_FACEPLANTED,
    FOX_INTERESTED, FOX_POUNCING, FOX_SITTING, FOX_SLEEPING, FoxSound, FoxView, MobView, Owner,
    SunView, body_box, boxes_intersect,
};

use super::obstacle;
use super::snow::Monster;
use super::world::World;

pub const CHICKEN: &str = "minecraft:chicken";
pub const PREY_CLASS: &str = "Chicken";
pub const BITE: &str = "sound entity.fox.bite";
pub const REST: f64 = -0.0784;
const MAX_CROUCH: f32 = 5.0;
const CROUCH_STEP: f32 = 0.2;
const ALERT_INFLATE: [f64; 3] = [12.0, 6.0, 12.0];
const ITEM_INFLATE: [f64; 3] = [8.0; 3];
const PREY_HEIGHT: f64 = 4.0;
const PLAYER_SIZE: [f32; 2] = [0.6, 1.8];
const PREY_SIZE: [f32; 2] = [0.9, 0.9];
const PATH_STEPS: i32 = 6;
const PATH_HEIGHT: i32 = 4;
const PICK_FLAGS: i32 = 2;

#[derive(Default)]
pub struct Skulk {
    pub on: bool,
    pub flags: u8,
    pub crouch: f32,
    pub thunder: bool,
    pub mouth_full: bool,
    pub trusted: Option<i32>,
    pub trusted_hurt_by: Option<(i32, i32)>,
    pub hurters: HashSet<i32>,
    pub discrete: HashSet<i32>,
    pub picked: HashSet<[i32; 3]>,
    pub item_ready: bool,
}

impl Skulk {
    pub fn calm(&mut self) {
        self.flags &= !FOX_DEFENDING;
    }
}

pub fn torch(x: i32, z: i32) -> bool {
    x.wrapping_mul(13)
        .wrapping_add(z.wrapping_mul(29))
        .rem_euclid(23)
        == 0
}

pub fn snow(x: i32, z: i32) -> bool {
    x.wrapping_add(z).rem_euclid(2) == 0
}

pub fn berry(x: i32, z: i32) -> bool {
    x.wrapping_mul(11)
        .wrapping_add(z.wrapping_mul(23))
        .rem_euclid(61)
        == 7
}

impl World {
    fn fox_area(&self, inflate: [f64; 3]) -> [[f64; 3]; 2] {
        let [low, high] = body_box(self.body.position, [self.body.width, self.body.height]);
        [
            [0, 1, 2].map(|axis| low[axis] - inflate[axis]),
            [0, 1, 2].map(|axis| high[axis] + inflate[axis]),
        ]
    }

    fn hens(&self) -> impl Iterator<Item = &Monster> {
        self.hunt.monsters.iter().filter(|monster| !monster.enemy)
    }

    pub fn prey_near(&self, inflate: f64) -> Vec<Combatant> {
        let area = self.fox_area([inflate, PREY_HEIGHT, inflate]);
        self.hens()
            .filter(|hen| boxes_intersect(area, body_box(hen.position, PREY_SIZE)))
            .map(Monster::combatant)
            .collect()
    }

    pub fn fox_before(&mut self) {
        let live = self
            .target()
            .and_then(|id| self.glimpse(id))
            .is_some_and(|target| target.alive);
        if !live {
            self.hunt.skulk.flags &= !(FOX_CROUCHING | FOX_INTERESTED);
        }
        if self.has(FOX_SLEEPING) {
            self.body.jumping = false;
            self.body.xxa = 0.0;
            self.body.zza = 0.0;
        }
    }

    pub fn fox_after(&mut self) {
        if self.target().is_some() || self.hunt.skulk.thunder {
            self.hunt.skulk.flags &= !FOX_SLEEPING;
        }
        if self.has(FOX_SLEEPING) {
            self.hunt.skulk.flags &= !FOX_SITTING;
        }
        let skulk = &mut self.hunt.skulk;
        skulk.crouch = if skulk.flags & FOX_CROUCHING != 0 {
            (skulk.crouch + CROUCH_STEP).min(MAX_CROUCH)
        } else {
            0.0
        };
    }

    pub fn pause_fox_controls(&mut self) {
        if !self.hunt.skulk.on {
            return;
        }
        let tilted = [FOX_POUNCING, FOX_CROUCHING, FOX_INTERESTED, FOX_FACEPLANTED]
            .into_iter()
            .any(|flag| self.has(flag));
        self.controls.move_paused = !self.can_move();
        self.controls.look_paused = self.has(FOX_SLEEPING);
        self.body.keeps_x_rot = tilted;
    }
}

impl FoxView for World {
    fn fox_flags(&self) -> u8 {
        self.hunt.skulk.flags
    }

    fn set_fox_flag(&mut self, flag: u8, on: bool) {
        let flags = self.hunt.skulk.flags;
        self.hunt.skulk.flags = if on { flags | flag } else { flags & !flag };
    }

    fn jumping(&self) -> bool {
        self.body.jumping
    }

    fn input_idle(&self) -> bool {
        self.body.xxa == 0.0 && self.body.yya == 0.0 && self.body.zza == 0.0
    }

    fn thundering(&self) -> bool {
        self.hunt.skulk.thunder
    }

    fn in_powder_snow(&self) -> bool {
        false
    }

    fn has_shelter(&self) -> bool {
        let [x, y, z] = self.body.position;
        let top = y + f64::from(self.body.height);
        let block = [x.floor() as i32, top.floor() as i32, z.floor() as i32];
        !self.can_see_sky(block) && self.walk_target_value(block) >= 0.0
    }

    fn alertables(&self) -> Vec<Combatant> {
        let area = self.fox_area(ALERT_INFLATE);
        let skulk = &self.hunt.skulk;
        let hens = self
            .hens()
            .filter(|hen| boxes_intersect(area, body_box(hen.position, PREY_SIZE)))
            .map(Monster::combatant);
        let players = self
            .glimpses
            .iter()
            .filter(|player| boxes_intersect(area, body_box(player.glimpse.position, PLAYER_SIZE)))
            .filter(|player| {
                !player.spectator
                    && !player.creative
                    && skulk.trusted != Some(player.glimpse.id)
                    && !skulk.discrete.contains(&player.glimpse.id)
            })
            .map(Combatant::of_player);
        hens.chain(players).collect()
    }

    fn trusted(&self) -> Vec<Owner> {
        let Some(player) = self
            .hunt
            .skulk
            .trusted
            .and_then(|id| self.glimpses.iter().find(|player| player.glimpse.id == id))
        else {
            return Vec::new();
        };
        let hurt_by = self.hunt.skulk.trusted_hurt_by;
        vec![Owner {
            glimpse: player.glimpse,
            same_level: true,
            spectator: player.spectator,
            retaliates: true,
            hurt_by: hurt_by.map(|(culprit, _)| culprit),
            hurt_by_time: hurt_by.map_or(0, |(_, time)| time),
            hurt: None,
            hurt_time: 0,
        }]
    }

    fn trusts(&self, id: i32) -> bool {
        self.hunt.skulk.trusted == Some(id)
    }

    fn discrete(&self, id: i32) -> bool {
        self.hunt.skulk.discrete.contains(&id)
    }

    fn hurt_something(&self, id: i32) -> bool {
        self.hunt.skulk.hurters.contains(&id)
    }

    fn path_clear(&self, target: [f64; 3]) -> bool {
        let [x, y, z] = self.body.position;
        let (zdiff, xdiff) = (target[2] - z, target[0] - x);
        let slope = zdiff / xdiff;
        (0..PATH_STEPS).all(|step| {
            let fraction = f64::from(step as f32 / PATH_STEPS as f32);
            let dz = if slope == 0.0 { 0.0 } else { zdiff * fraction };
            let dx = if slope == 0.0 {
                xdiff * fraction
            } else {
                dz / slope
            };
            (1..PATH_HEIGHT).all(|height| {
                let block = [
                    (x + dx).floor() as i32,
                    (y + f64::from(height)).floor() as i32,
                    (z + dz).floor() as i32,
                ];
                !(block[1] == 1 && torch(block[0], block[2]))
            })
        })
    }

    fn on_snow(&self) -> bool {
        let [x, y, z] = self.body.block_position();
        y == 0 && obstacle(x, z) != 0 && !berry(x, z) && snow(x, z)
    }

    fn mouth_empty(&self) -> bool {
        !self.hunt.skulk.mouth_full
    }

    fn loose_items(&self) -> Vec<i32> {
        if !self.hunt.skulk.item_ready {
            return Vec::new();
        }
        self.items_near(ITEM_INFLATE)
            .into_iter()
            .map(|item| item.id)
            .collect()
    }

    fn ripe_berries(&self, [x, y, z]: [i32; 3]) -> bool {
        y == 0 && obstacle(x, z) != 0 && berry(x, z) && !self.hunt.skulk.picked.contains(&[x, y, z])
    }

    fn pick_berries(&mut self, [x, y, z]: [i32; 3]) {
        self.hunt.skulk.mouth_full = true;
        self.hunt.skulk.picked.insert([x, y, z]);
        self.events
            .push("sound block.sweet_berry_bush.pick_berries".to_owned());
        self.events
            .push(format!("setBlock {x} {y} {z} {PICK_FLAGS}"));
    }

    fn fox_sound(&mut self, sound: FoxSound) {
        let name = match sound {
            FoxSound::Aggro => "aggro",
            FoxSound::Sniff => "sniff",
            FoxSound::Bite => "bite",
        };
        self.events.push(format!("sound entity.fox.{name}"));
    }

    fn clear_partner_states(&mut self, _partner: i32) {}

    fn fully_crouched(&self) -> bool {
        self.hunt.skulk.crouch == MAX_CROUCH
    }

    fn reset_crouch(&mut self) {
        self.hunt.skulk.crouch = 0.0;
    }
}
