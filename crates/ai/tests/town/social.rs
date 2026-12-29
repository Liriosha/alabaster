use std::collections::HashSet;

use calcite_ai::Glimpse;
use calcite_ai::brain::behaviors::throw_delta;
use calcite_ai::brain::mobs::villager::{
    HeldSeen, OfferFace, Pantry, SocialKinds, SocialView, Stack,
};
use calcite_ai::brain::{Category, Living};
use calcite_random::{LegacyRandom, RandomSource};

use super::farm::{AIR, BONE_MEAL, BREAD, CARROT, WHEAT_SEEDS};
use super::rest::VILLAGER_KIND;
use super::{ARMORER, FARMER, NITWIT, NONE, Town, Townie};

pub const WHEAT: u32 = 5;
pub const EMERALD: u32 = 6;
pub const ITEM_NAMES: [&str; 7] = [
    "air",
    "wheat_seeds",
    "bone_meal",
    "bread",
    "carrot",
    "wheat",
    "emerald",
];
pub const PLAYER_KIND: u32 = 3;
pub const CAT_KIND: u32 = 4;
pub const CAT: i32 = 40;
pub const CHILD: i32 = 50;
const VILLAGER_EYE: f64 = 1.62;
const VILLAGER_SIZE: [f32; 2] = [0.6, 1.95];
const PLAYER_EYE: f64 = 1.62;
const PLAYER_SIZE: [f32; 2] = [0.6, 1.8];
const CAT_SIZE: [f32; 2] = [0.6, 0.7];
const BELL_EVENT: &str = "1 2";
const BELL_PITCH_BITS: u32 = 0x3f80_0000;

pub struct Player {
    pub id: i32,
    pub position: [f64; 3],
    pub main: Option<u32>,
    pub hero: bool,
    pub alive: bool,
}

pub struct Social {
    pub players: Vec<Player>,
    pub cat: [f64; 3],
    pub sight: HashSet<i32>,
    pub offers: Vec<OfferFace<u32>>,
    pub trading: Option<i32>,
    pub water: bool,
    pub hurt: bool,
    pub bells: HashSet<[i32; 3]>,
    pub entity_random: LegacyRandom,
    pub breed_script: LegacyRandom,
    pub child_home: Option<[i32; 3]>,
}

impl Default for Social {
    fn default() -> Social {
        Social {
            players: Vec::new(),
            cat: [0.0; 3],
            sight: HashSet::new(),
            offers: Vec::new(),
            trading: None,
            water: false,
            hurt: false,
            bells: HashSet::new(),
            entity_random: LegacyRandom::new(0),
            breed_script: LegacyRandom::new(0),
            child_home: None,
        }
    }
}

pub fn max_stack(item: u32) -> i32 {
    if item == WHEAT_SEEDS { 16 } else { 64 }
}

fn nutrition(item: u32) -> Option<i32> {
    match item {
        BREAD => Some(4),
        CARROT => Some(1),
        _ => None,
    }
}

fn glimpse(id: i32, position: [f64; 3], eye: f64, size: [f32; 2], alive: bool) -> Glimpse {
    Glimpse {
        id,
        position,
        eye_y: position[1] + eye,
        rotation: [0.0; 2],
        alive,
        size,
    }
}

fn living(glimpse: Glimpse, kind: u32, category: Category, baby: bool) -> Living {
    let eye_height = glimpse.eye_y - glimpse.position[1];
    Living {
        glimpse,
        kind,
        category,
        seen_by_anyone: true,
        visibility: 1.0,
        spectator: false,
        eye_height,
        baby,
        panicking: false,
    }
}

impl Town {
    pub fn townie_mut(&mut self, id: i32) -> Option<&mut Townie> {
        std::iter::once(&mut self.body)
            .chain(self.neighbours.iter_mut())
            .find(|townie| townie.id == id)
    }

    pub fn seen(&self, id: i32) -> Option<Living> {
        if let Some(townie) = self.townie(id) {
            return Some(living(
                glimpse(
                    id,
                    townie.position,
                    VILLAGER_EYE,
                    VILLAGER_SIZE,
                    townie.alive,
                ),
                VILLAGER_KIND,
                Category::Misc,
                townie.baby,
            ));
        }
        if let Some(player) = self.social.players.iter().find(|player| player.id == id) {
            return Some(living(
                glimpse(id, player.position, PLAYER_EYE, PLAYER_SIZE, player.alive),
                PLAYER_KIND,
                Category::Misc,
                false,
            ));
        }
        (id == CAT).then(|| {
            living(
                glimpse(id, self.social.cat, 0.0, CAT_SIZE, true),
                CAT_KIND,
                Category::Creature,
                false,
            )
        })
    }
}

impl SocialView for Town {
    type Shown = u32;

    fn social_kinds(&self) -> SocialKinds {
        SocialKinds {
            villager: VILLAGER_KIND,
            player: PLAYER_KIND,
            cat: CAT_KIND,
        }
    }

    fn entity_random(&mut self) -> &mut LegacyRandom {
        &mut self.social.entity_random
    }

    fn alive(&self) -> bool {
        self.body.alive
    }

    fn pantry(&self, villager: i32) -> Option<Pantry> {
        let townie = self.townie(villager)?;
        let stacks = townie
            .stacks
            .iter()
            .map(|&(item, count)| {
                (item != AIR && count > 0).then(|| Stack {
                    item,
                    count,
                    max_stack: max_stack(item),
                    nutrition: nutrition(item),
                })
            })
            .collect();
        Some(Pantry {
            food_level: townie.food_level,
            age: if townie.baby { -1 } else { 0 },
            sleeping: townie.sleeping,
            stacks,
        })
    }

    fn set_food_level(&mut self, villager: i32, level: i32) {
        if let Some(townie) = self.townie_mut(villager) {
            townie.food_level = level;
        }
    }

    fn remove_items(&mut self, villager: i32, slot: usize, count: i32) {
        let Some(townie) = self.townie_mut(villager) else {
            return;
        };
        let stack = &mut townie.stacks[slot];
        stack.1 -= count.min(stack.1);
        if stack.1 <= 0 {
            *stack = (AIR, 0);
        }
    }

    fn requested_items(&self, profession: u32) -> Vec<u32> {
        if profession == FARMER {
            vec![WHEAT, WHEAT_SEEDS, BONE_MEAL]
        } else {
            Vec::new()
        }
    }

    fn wheat(&self) -> u32 {
        WHEAT
    }

    fn throw_from_slot(&mut self, slot: usize, count: i32, target: [f64; 3]) {
        let stack = &mut self.body.stacks[slot];
        stack.1 -= count;
        if stack.1 <= 0 {
            *stack = (AIR, 0);
        }
        let delta = throw_delta(self.body.position, target);
        let [x, y, z] = delta.map(|axis| axis.to_bits() as i64);
        self.body.log.push(format!("spawn {x} {y} {z}"));
    }

    fn gossip_with(&mut self, other: i32, time: i64) {
        self.body.log.push(format!("gossip {other} {time}"));
    }

    fn breed(&mut self, partner: i32, bed: [i32; 3]) -> bool {
        let born = self.social.breed_script.next_int_bounded(3) != 0;
        self.body.log.push(format!("offspring {partner} {born}"));
        if !born {
            return false;
        }
        self.body.log.push(format!("age {} 6000", self.body.id));
        if let Some(townie) = self.townie_mut(partner) {
            townie.log.push(format!("age {partner} 6000"));
        }
        self.body.log.push(format!("age {CHILD} -24000"));
        self.body.log.push("spawn 0 0 0".to_owned());
        self.body.log.push("event 12".to_owned());
        self.social.child_home = Some(bed);
        true
    }

    fn path_reaches(&mut self, [x, y, z]: [i32; 3], accuracy: i32) -> bool {
        let outcome = self.body.path_script.next_int_bounded(3);
        self.body
            .log
            .push(format!("path {x},{y},{z} {accuracy} -> {outcome}"));
        outcome == 2
    }

    fn is_village(&self, _block: [i32; 3]) -> bool {
        panic!("the social scene never makes a kid flee")
    }

    fn land_random_pos(&mut self, _horizontal: i32, _vertical: i32) -> Option<[f64; 3]> {
        panic!("the social scene never makes a kid flee")
    }

    fn trading_player(&self) -> Option<i32> {
        self.social.trading
    }

    fn touching_water(&self) -> bool {
        self.social.water
    }

    fn hurt_recently(&self) -> bool {
        self.social.hurt
    }

    fn held_by(&self, player: i32) -> HeldSeen {
        let main = self
            .social
            .players
            .iter()
            .find(|found| found.id == player)
            .and_then(|found| found.main);
        HeldSeen {
            main,
            ..HeldSeen::default()
        }
    }

    fn offers(&mut self) -> Option<Vec<OfferFace<u32>>> {
        Some(self.social.offers.clone())
    }

    fn hold_in_main_hand(&mut self, shown: Option<&u32>, drop_chance: f32) {
        let item = ITEM_NAMES[shown.copied().unwrap_or(AIR) as usize];
        self.body.log.push(format!("hold mainhand {item}"));
        self.body
            .log
            .push(format!("drop mainhand {}", drop_chance.to_bits() as i32));
    }

    fn hero(&self, player: i32) -> bool {
        self.social
            .players
            .iter()
            .any(|found| found.id == player && found.hero)
    }

    fn profession_key(&self, profession: u32) -> Option<String> {
        let name = match profession {
            NONE => "none",
            FARMER => "farmer",
            NITWIT => "nitwit",
            ARMORER => "armorer",
            _ => return None,
        };
        Some(format!("minecraft:{name}"))
    }

    fn throw_gift(&mut self, table: &str, _target: [f64; 3]) {
        let path = table.strip_prefix("minecraft:").unwrap_or(table);
        self.body.log.push(format!("gift {path}"));
    }

    fn bell_at(&self, pos: [i32; 3]) -> bool {
        self.social.bells.contains(&pos)
    }

    fn ring_bell(&mut self, [x, y, z]: [i32; 3]) {
        self.body
            .log
            .push(format!("blockEvent {x} {y} {z} {BELL_EVENT}"));
        self.body
            .log
            .push(format!("sound {}", BELL_PITCH_BITS as i32));
    }

    fn raid_at(&self, _block: [i32; 3]) -> bool {
        false
    }
}
