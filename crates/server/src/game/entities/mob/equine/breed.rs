use super::super::voice::{Voice, sound_id};
use super::{
    CAMEL, CAMEL_HUSK, DONKEY, HORSE, LLAMA, MULE, SKELETON_HORSE, TRADER_LLAMA, ZOMBIE_HORSE,
};
use crate::physics::Dimensions;

const HORSE_BABY_DIMENSIONS: Dimensions = Dimensions {
    width: 0.977_539_06,
    height: 1.12,
    eye_height: 1.064,
};
const CHESTED_BABY_SCALE: f32 = 0.5;
const CHESTED_COLUMNS: usize = 5;
const UNDEAD_BABY_SCALE: f32 = 0.7;
const HORSE_BABY_SCALE: f32 = 0.7;
const HORSE_BABY_SEAT_DROP: f32 = 0.125;
const UNDEAD_BABY_SEAT_DROP: f32 = 0.25;
const CHESTED_BABY_SEAT_RISE: f32 = 0.031_25;
const CHESTED_BABY_SEAT_BACK: f32 = -0.3125;
const LLAMA_BABY_SEAT_DROP: f32 = 0.25;
const LLAMA_BABY_SEAT_BACK: f32 = -0.3;
const LLAMA_HEIGHT: f32 = 1.87;
const DONKEY_HEIGHT: f32 = 1.5;
const TALL_HEIGHT: f32 = 1.6;
const HORSE_FOOD: &str = "minecraft:horse_food";
const ZOMBIE_HORSE_FOOD: &str = "minecraft:zombie_horse_food";
const LLAMA_FOOD: &str = "minecraft:llama_food";
const CAMEL_FOOD: &str = "minecraft:camel_food";
const CAMEL_HUSK_FOOD: &str = "minecraft:camel_husk_food";
const CAMEL_BABY_DIMENSIONS: Dimensions = Dimensions {
    width: 0.95,
    height: 1.4,
    eye_height: 1.38,
};
const HORSE_JUMP: &str = "minecraft:entity.horse.jump";
const SKELETON_JUMP_WATER: &str = "minecraft:entity.skeleton_horse.jump_water";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Breed {
    Horse,
    Donkey,
    Mule,
    Skeleton,
    Zombie,
    Llama,
    TraderLlama,
    Camel,
    CamelHusk,
}

fn aged(baby: bool, adult: &str, young: &str) -> u32 {
    sound_id(if baby { young } else { adult })
}

impl Breed {
    pub fn of_name(name: &str) -> Option<Breed> {
        match name {
            HORSE => Some(Breed::Horse),
            DONKEY => Some(Breed::Donkey),
            MULE => Some(Breed::Mule),
            SKELETON_HORSE => Some(Breed::Skeleton),
            ZOMBIE_HORSE => Some(Breed::Zombie),
            LLAMA => Some(Breed::Llama),
            TRADER_LLAMA => Some(Breed::TraderLlama),
            CAMEL => Some(Breed::Camel),
            CAMEL_HUSK => Some(Breed::CamelHusk),
            _ => None,
        }
    }

    pub fn of_type(kind: usize) -> Option<Breed> {
        Breed::of_name(calcite_data::entity_types()[kind].name)
    }

    pub fn type_name(self) -> &'static str {
        match self {
            Breed::Horse => HORSE,
            Breed::Donkey => DONKEY,
            Breed::Mule => MULE,
            Breed::Skeleton => SKELETON_HORSE,
            Breed::Zombie => ZOMBIE_HORSE,
            Breed::Llama => LLAMA,
            Breed::TraderLlama => TRADER_LLAMA,
            Breed::Camel => CAMEL,
            Breed::CamelHusk => CAMEL_HUSK,
        }
    }

    pub fn class_name(self) -> &'static str {
        match self {
            Breed::Horse => "Horse",
            Breed::Donkey => "Donkey",
            Breed::Mule => "Mule",
            Breed::Skeleton => "SkeletonHorse",
            Breed::Zombie => "ZombieHorse",
            Breed::Llama => "Llama",
            Breed::TraderLlama => "TraderLlama",
            Breed::Camel => "Camel",
            Breed::CamelHusk => "CamelHusk",
        }
    }

    fn family(self) -> &'static str {
        match self {
            Breed::Horse => "horse",
            Breed::Donkey => "donkey",
            Breed::Mule => "mule",
            Breed::Skeleton => "skeleton_horse",
            Breed::Zombie => "zombie_horse",
            Breed::Llama | Breed::TraderLlama => "llama",
            Breed::Camel => "camel",
            Breed::CamelHusk => "camel_husk",
        }
    }

    pub fn own_sound(self, name: &str) -> u32 {
        sound_id(&format!("minecraft:entity.{}.{name}", self.family()))
    }

    fn sound(self, baby: bool, name: &str) -> u32 {
        match self {
            Breed::Horse => aged(
                baby,
                &format!("minecraft:entity.horse.{name}"),
                &format!("minecraft:entity.baby_horse.{name}"),
            ),
            Breed::Donkey
            | Breed::Mule
            | Breed::Skeleton
            | Breed::Zombie
            | Breed::Llama
            | Breed::TraderLlama
            | Breed::Camel
            | Breed::CamelHusk => self.own_sound(name),
        }
    }

    pub fn eating_sound(self, baby: bool) -> Option<u32> {
        (self != Breed::Skeleton).then(|| self.sound(baby, "eat"))
    }

    pub fn angry_sound(self, baby: bool) -> Option<u32> {
        (self != Breed::Skeleton && !self.camel()).then(|| self.sound(baby, "angry"))
    }

    pub fn voice(self, baby: bool, voice: Voice, eye_in_water: bool) -> Option<u32> {
        let name = match voice {
            Voice::Ambient if self == Breed::Skeleton && eye_in_water => "ambient_water",
            Voice::Ambient => "ambient",
            Voice::Hurt => "hurt",
            Voice::Death => "death",
            Voice::Eat | Voice::Step => return None,
        };
        Some(self.sound(baby, name))
    }

    pub fn jump_sound(self, in_water: bool) -> u32 {
        match self {
            Breed::Horse | Breed::Donkey | Breed::Mule => self.own_sound("jump"),
            Breed::Skeleton if in_water => sound_id(SKELETON_JUMP_WATER),
            Breed::Skeleton
            | Breed::Zombie
            | Breed::Llama
            | Breed::TraderLlama
            | Breed::Camel
            | Breed::CamelHusk => sound_id(HORSE_JUMP),
        }
    }

    pub fn chest_sound(self) -> Option<u32> {
        self.carries_chests().then(|| self.own_sound("chest"))
    }

    pub fn gallops(self) -> bool {
        !self.carries_chests()
    }

    pub fn undead(self) -> bool {
        matches!(self, Breed::Skeleton | Breed::Zombie)
    }

    pub fn llama(self) -> bool {
        matches!(self, Breed::Llama | Breed::TraderLlama)
    }

    pub fn camel(self) -> bool {
        matches!(self, Breed::Camel | Breed::CamelHusk)
    }

    pub fn always_tame(self) -> bool {
        self.camel()
    }

    pub fn rears(self) -> bool {
        !self.llama() && !self.camel()
    }

    pub fn grazes(self) -> bool {
        !self.llama()
    }

    pub fn max_temper(self) -> i32 {
        if self.llama() {
            super::llama::MAX_TEMPER
        } else {
            super::steed::MAX_TEMPER
        }
    }

    pub fn mob_controllable(self) -> bool {
        matches!(self, Breed::Zombie | Breed::CamelHusk)
    }

    pub fn food_tag(self) -> &'static str {
        match self {
            Breed::Zombie => ZOMBIE_HORSE_FOOD,
            Breed::Llama | Breed::TraderLlama => LLAMA_FOOD,
            Breed::Camel => CAMEL_FOOD,
            Breed::CamelHusk => CAMEL_HUSK_FOOD,
            Breed::Horse | Breed::Donkey | Breed::Mule | Breed::Skeleton => HORSE_FOOD,
        }
    }

    pub fn carries_chests(self) -> bool {
        matches!(
            self,
            Breed::Donkey | Breed::Mule | Breed::Llama | Breed::TraderLlama
        )
    }

    pub fn chest_columns(self, strength: i32) -> usize {
        if self.llama() {
            strength.max(0) as usize
        } else {
            CHESTED_COLUMNS
        }
    }

    pub fn uses_every_slot(self) -> bool {
        !matches!(
            self,
            Breed::Donkey | Breed::Mule | Breed::Camel | Breed::CamelHusk
        )
    }

    pub fn step_sound(self, baby: bool) -> &'static str {
        if baby {
            "minecraft:entity.baby_horse.step"
        } else {
            "minecraft:entity.horse.step"
        }
    }

    pub fn breath_sound(self, baby: bool) -> Option<&'static str> {
        (self == Breed::Horse).then_some(if baby {
            "minecraft:entity.baby_horse.breathe"
        } else {
            "minecraft:entity.horse.breathe"
        })
    }

    pub fn land_sound(self, baby: bool) -> &'static str {
        if baby {
            "minecraft:entity.baby_horse.land"
        } else {
            "minecraft:entity.horse.land"
        }
    }

    pub fn baby_seat(self) -> [f64; 3] {
        let (y, z, scale) = match self {
            Breed::Horse => (TALL_HEIGHT - HORSE_BABY_SEAT_DROP, 0.0, HORSE_BABY_SCALE),
            Breed::Donkey => (
                DONKEY_HEIGHT + CHESTED_BABY_SEAT_RISE,
                CHESTED_BABY_SEAT_BACK,
                CHESTED_BABY_SCALE,
            ),
            Breed::Mule => (
                TALL_HEIGHT + CHESTED_BABY_SEAT_RISE,
                CHESTED_BABY_SEAT_BACK,
                CHESTED_BABY_SCALE,
            ),
            Breed::Skeleton | Breed::Zombie => {
                (TALL_HEIGHT - UNDEAD_BABY_SEAT_DROP, 0.0, UNDEAD_BABY_SCALE)
            }
            Breed::Llama | Breed::TraderLlama => (
                LLAMA_HEIGHT - LLAMA_BABY_SEAT_DROP,
                LLAMA_BABY_SEAT_BACK,
                CHESTED_BABY_SCALE,
            ),
            Breed::Camel | Breed::CamelHusk => unreachable!("a camel seats its riders itself"),
        };
        let scale = f64::from(scale);
        [0.0, f64::from(y) * scale, f64::from(z) * scale]
    }

    pub fn foal_with(self, partner: Breed) -> Option<Breed> {
        match (self, partner) {
            (Breed::Horse, Breed::Horse) => Some(Breed::Horse),
            (Breed::Horse, Breed::Donkey) | (Breed::Donkey, Breed::Horse) => Some(Breed::Mule),
            (Breed::Donkey, Breed::Donkey) => Some(Breed::Donkey),
            (Breed::Llama | Breed::TraderLlama, Breed::Llama | Breed::TraderLlama) => Some(self),
            (Breed::Camel, Breed::Camel | Breed::CamelHusk) => Some(Breed::Camel),
            _ => None,
        }
    }

    pub fn mates_with(self, partner: Breed) -> bool {
        self.foal_with(partner).is_some()
    }

    pub fn mixes_stats(self) -> bool {
        matches!(
            self,
            Breed::Horse | Breed::Donkey | Breed::Llama | Breed::TraderLlama
        )
    }

    pub fn baby_dimensions(self, adult: Dimensions) -> Dimensions {
        match self {
            Breed::Horse => HORSE_BABY_DIMENSIONS,
            Breed::Donkey | Breed::Mule | Breed::Llama | Breed::TraderLlama => {
                adult.scaled(CHESTED_BABY_SCALE)
            }
            Breed::Skeleton | Breed::Zombie => adult.scaled(UNDEAD_BABY_SCALE),
            Breed::Camel | Breed::CamelHusk => CAMEL_BABY_DIMENSIONS,
        }
    }
}
