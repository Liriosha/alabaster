use calcite_ai::{
    AvoidEntityGoal, FloatGoal, LookAtMobGoal, LookAtPlayerGoal, LookAtTradingPlayerGoal,
    MoveTowardsRestrictionGoal, PanicGoal, RandomStrollGoal, Threats, TradeWithPlayerGoal,
    UseItemGoal, WanderToPositionGoal,
};
use calcite_items::{ItemStack, MerchantOffer};
use calcite_nbt::{Compound, Tag};

use super::ageable::Ageable;
use super::interact::{held_is, stack_of};
use super::simple_container::SimpleContainer;
use super::view::MobCtx;
use super::voice::{Voice, sound_id};
use super::{MobKind, MobState};
use crate::game::entities::data::{INVISIBLE_FLAG, SynchedData};
use crate::game::entities::entity::{Behavior, Entity};

pub const WANDERING_TRADER: &str = "minecraft:wandering_trader";
pub const TRADE_SETS: [&str; 3] = [
    "minecraft:wandering_trader/buying",
    "minecraft:wandering_trader/uncommon",
    "minecraft:wandering_trader/common",
];
const INVENTORY_SIZE: usize = 8;
const POTION: &str = "minecraft:potion";
const INVISIBILITY: &str = "minecraft:invisibility";
const MILK_BUCKET: &str = "minecraft:milk_bucket";
const DISAPPEARED: &str = "minecraft:entity.wandering_trader.disappeared";
const REAPPEARED: &str = "minecraft:entity.wandering_trader.reappeared";
const DRINK_MILK: &str = "minecraft:entity.wandering_trader.drink_milk";
const DRINK_POTION: &str = "minecraft:entity.wandering_trader.drink_potion";
const AVOID_SPEED: f64 = 0.5;
const PANIC_SPEED: f64 = 0.5;
const WANDER_STOP_DISTANCE: f64 = 2.0;
const WALK_SPEED: f64 = 0.35;
const INTERACT_DISTANCE: f32 = 3.0;
const INTERACT_PROBABILITY: f32 = 1.0;
const LOOK_DISTANCE: f32 = 8.0;
const THREATS: [(Threats, f32); 7] = [
    (Threats::Zombies, 8.0),
    (Threats::Evokers, 12.0),
    (Threats::Vindicators, 8.0),
    (Threats::Vexes, 8.0),
    (Threats::Pillagers, 15.0),
    (Threats::Illusioners, 12.0),
    (Threats::Zoglins, 10.0),
];

pub struct WanderingTrader {
    pub ageable: Ageable,
    pub offers: Option<Vec<MerchantOffer>>,
    pub inventory: SimpleContainer,
    pub trading_player: Option<i32>,
    pub despawn_delay: i32,
    pub wander_target: Option<[i32; 3]>,
}

impl Default for WanderingTrader {
    fn default() -> WanderingTrader {
        WanderingTrader {
            ageable: Ageable::default(),
            offers: None,
            inventory: SimpleContainer::new(INVENTORY_SIZE),
            trading_player: None,
            despawn_delay: 0,
            wander_target: None,
        }
    }
}

impl WanderingTrader {
    pub fn save(&self, put: &mut impl FnMut(&str, Tag)) {
        if let Some(offers) = &self.offers {
            put("Offers", calcite_items::encode_offers(offers));
        }
        put("Inventory", self.inventory.save());
        put("DespawnDelay", Tag::Int(self.despawn_delay));
        if let Some(target) = self.wander_target {
            put("wander_target", Tag::IntArray(target.to_vec()));
        }
    }

    pub fn load(&mut self, tag: &Compound, data: &mut SynchedData) {
        self.offers = tag.get("Offers").and_then(calcite_items::decode_offers);
        self.inventory
            .load(tag.list("Inventory").unwrap_or_default());
        self.despawn_delay = tag.int("DespawnDelay").unwrap_or(0);
        self.wander_target = match tag.int_array("wander_target") {
            Some(&[x, y, z]) => Some([x, y, z]),
            _ => None,
        };
        let age = self.ageable.age.max(0);
        self.ageable.set_age(data, age);
    }

    pub fn tick_despawn(&mut self) -> bool {
        if self.despawn_delay <= 0 || self.trading_player.is_some() {
            return false;
        }
        self.despawn_delay -= 1;
        self.despawn_delay == 0
    }
}

pub fn voice(trader: &WanderingTrader, voice: Voice) -> Option<u32> {
    let name = match voice {
        Voice::Ambient if trader.trading_player.is_some() => {
            "minecraft:entity.wandering_trader.trade"
        }
        Voice::Ambient => "minecraft:entity.wandering_trader.ambient",
        Voice::Hurt => "minecraft:entity.wandering_trader.hurt",
        Voice::Death => "minecraft:entity.wandering_trader.death",
        Voice::Eat | Voice::Step => return None,
    };
    Some(sound_id(name))
}

pub fn consume_sound(stack: &ItemStack) -> u32 {
    sound_id(if held_is(stack, MILK_BUCKET) {
        DRINK_MILK
    } else {
        DRINK_POTION
    })
}

pub fn trader_of(entity: &Entity) -> Option<&WanderingTrader> {
    match &entity.behavior {
        Behavior::Mob(mob) => match &mob.kind {
            MobKind::Trader(trader) => Some(trader),
            _ => None,
        },
        _ => None,
    }
}

pub fn trader_of_mut(entity: &mut Entity) -> Option<&mut WanderingTrader> {
    match &mut entity.behavior {
        Behavior::Mob(mob) => match &mut mob.kind {
            MobKind::Trader(trader) => Some(trader),
            _ => None,
        },
        _ => None,
    }
}

fn hides(mob: &MobCtx<'_>) -> bool {
    mob.me.world.levels[mob.me.level].is_dark_outside() && !mob.data.flag(INVISIBLE_FLAG)
}

fn shows(mob: &MobCtx<'_>) -> bool {
    mob.me.world.levels[mob.me.level].is_bright_outside() && mob.data.flag(INVISIBLE_FLAG)
}

pub fn register_goals(mob: &mut MobState) {
    mob.navigation.path.set_can_float(true);
    let invisibility = super::raider::potion_stack(POTION, INVISIBILITY);
    let goals = &mut mob.selectors.goals;
    goals.add_goal(0, Box::new(FloatGoal::new()));
    goals.add_goal(
        0,
        Box::new(UseItemGoal::new(
            invisibility,
            Some(sound_id(DISAPPEARED)),
            hides,
        )),
    );
    goals.add_goal(
        0,
        Box::new(UseItemGoal::new(
            stack_of(MILK_BUCKET),
            Some(sound_id(REAPPEARED)),
            shows,
        )),
    );
    goals.add_goal(1, Box::new(TradeWithPlayerGoal));
    for (threat, distance) in THREATS {
        goals.add_goal(
            1,
            Box::new(AvoidEntityGoal::new(
                threat,
                distance,
                AVOID_SPEED,
                AVOID_SPEED,
            )),
        );
    }
    goals.add_goal(1, Box::new(PanicGoal::new(PANIC_SPEED)));
    goals.add_goal(1, Box::new(LookAtTradingPlayerGoal::default()));
    goals.add_goal(
        2,
        Box::new(WanderToPositionGoal::new(WANDER_STOP_DISTANCE, WALK_SPEED)),
    );
    goals.add_goal(4, Box::new(MoveTowardsRestrictionGoal::new(WALK_SPEED)));
    goals.add_goal(8, Box::new(RandomStrollGoal::water_avoiding(WALK_SPEED)));
    goals.add_goal(
        9,
        Box::new(LookAtPlayerGoal::interact(
            INTERACT_DISTANCE,
            INTERACT_PROBABILITY,
        )),
    );
    goals.add_goal(10, Box::new(LookAtMobGoal::new(LOOK_DISTANCE)));
}
