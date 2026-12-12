use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::effect_ids::BREATH_OF_THE_NAUTILUS;
use calcite_protocol::play::{self, ClickInput, PlayerAction};

use super::containers::click;
use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::{sneak_on, use_on};
use super::party::{Party, compare_parties};
use super::players::{OPERATOR, uuid_array};

pub const GROUP: &str = "nautiluses";

const SETTLE: Duration = Duration::from_millis(1500);
const DASH_SETTLE: Duration = Duration::from_millis(3000);
const ANY_ENTITY: i32 = 0;
const COD: i16 = 0;
const COD_BUCKET: i16 = 1;
const PUFFERFISH: i16 = 2;
const SADDLE: i16 = 3;
const ARMOR: i16 = 4;
const LEAD: i16 = 5;
const SHEARS: i16 = 6;
const SPARE_SADDLE: i16 = 7;
const EMPTY: i16 = 8;
const DASH_POWER: i32 = 60;
const SADDLE_GEAR: i16 = 0;
const ARMOR_GEAR: i16 = 1;
const FIRST_MENU: i32 = 1;
const RIDDEN_MENU: i32 = 2;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "clear @s",
    "summon marker ~ ~ ~ {Tags:[\"home\"],UUID:[I;9,9,2,1]}",
    "fill ~-14 ~-1 ~-9 ~9 ~-1 ~9 minecraft:stone",
    "fill ~1 ~-1 ~-6 ~9 ~3 ~6 minecraft:glass hollow",
    "fill ~2 ~ ~-5 ~8 ~2 ~5 minecraft:water",
    "fill ~-14 ~-1 ~-1 ~-12 ~1 ~1 minecraft:stone hollow",
    "fill ~-14 ~-1 ~-7 ~-12 ~1 ~-5 minecraft:stone hollow",
    "item replace entity @s hotbar.0 with minecraft:cod 8",
    "item replace entity @s hotbar.1 with minecraft:cod_bucket",
    "item replace entity @s hotbar.2 with minecraft:pufferfish 4",
    "item replace entity @s hotbar.3 with minecraft:saddle",
    "item replace entity @s hotbar.4 with minecraft:iron_nautilus_armor",
    "item replace entity @s hotbar.5 with minecraft:lead 3",
    "item replace entity @s hotbar.6 with minecraft:shears",
    "item replace entity @s hotbar.7 with minecraft:saddle",
    "scoreboard objectives add sailed minecraft.custom:minecraft.nautilus_one_cm",
    "scoreboard objectives setdisplay sidebar sailed",
];
const SYNC_STEP: &str = "tick step 3";
const HOME: &[&str] = &["tp @s @e[tag=home,limit=1]"];
const PUT_ARMOR_AWAY: &[&str] = &[
    "data get entity @s Inventory",
    "clear @s minecraft:iron_nautilus_armor",
];
const DISMOUNT: &[&str] = &["ride @s dismount", "tp @s @e[tag=home,limit=1]"];
const SEAT: &[&str] = &["data get entity @s Pos"];
const DASH_WAIT: &[&str] = &[
    "data get entity @s active_effects[{id:\"minecraft:breath_of_the_nautilus\"}].show_icon",
    "data get entity @s active_effects[{id:\"minecraft:breath_of_the_nautilus\"}].ambient",
];

const WILD: usize = 0;
const ANGRY: usize = 1;
const TAME: usize = 2;
const CALF: usize = 3;
const HURT: usize = 4;
const ZOMBIE: usize = 5;
const JOCKEY: usize = 6;
const LANDER: usize = 7;

fn school() -> Vec<String> {
    let owner = uuid_array(OPERATOR);
    vec![
        "summon nautilus ~3 ~ ~-4 {NoAI:1b,UUID:[I;9,9,1,1],Tags:[\"wild\"]}".to_owned(),
        r#"summon nautilus ~3 ~ ~-2 {NoAI:1b,UUID:[I;9,9,1,2],Tags:["angry"],Brain:{memories:{"minecraft:angry_at":{value:[I;1,2,3,4],ttl:400L}}}}"#.to_owned(),
        format!("summon nautilus ~3 ~ ~ {{NoAI:1b,UUID:[I;9,9,1,3],Owner:{owner},Tags:[\"tame\"]}}"),
        "summon nautilus ~3 ~ ~4 {NoAI:1b,UUID:[I;9,9,1,4],Age:-24000,Tags:[\"calf\"]}".to_owned(),
        format!("summon nautilus ~6 ~ ~-4 {{NoAI:1b,UUID:[I;9,9,1,5],Owner:{owner},Health:10f,Tags:[\"hurt\"]}}"),
        format!("summon zombie_nautilus ~6 ~ ~ {{NoAI:1b,UUID:[I;9,9,1,6],Owner:{owner},Age:-24000,variant:\"minecraft:warm\",Tags:[\"zombie\"]}}"),
        r#"summon zombie_nautilus ~6 ~ ~4 {NoAI:1b,UUID:[I;9,9,1,7],Tags:["jockey"],Passengers:[{id:"minecraft:drowned",NoAI:1b,Silent:1b,UUID:[I;9,9,1,8]}]}"#.to_owned(),
        format!("summon nautilus ~-3 ~ ~ {{NoAI:1b,UUID:[I;9,9,1,9],Owner:{owner},Tags:[\"lander\"],equipment:{{saddle:{{id:\"minecraft:saddle\"}}}}}}"),
    ]
}

const SIZES: &[&str] = &[
    "execute at @e[tag=tame,limit=1] positioned ~ ~0.94 ~ if entity @e[tag=tame,dx=0,dy=0,dz=0]",
    "execute at @e[tag=tame,limit=1] positioned ~ ~0.96 ~ if entity @e[tag=tame,dx=0,dy=0,dz=0]",
    "execute at @e[tag=tame,limit=1] positioned ~0.86 ~ ~ if entity @e[tag=tame,dx=0,dy=0,dz=0]",
    "execute at @e[tag=tame,limit=1] positioned ~0.88 ~ ~ if entity @e[tag=tame,dx=0,dy=0,dz=0]",
    "execute at @e[tag=calf,limit=1] positioned ~ ~0.47 ~ if entity @e[tag=calf,dx=0,dy=0,dz=0]",
    "execute at @e[tag=calf,limit=1] positioned ~ ~0.48 ~ if entity @e[tag=calf,dx=0,dy=0,dz=0]",
    "execute at @e[tag=zombie,limit=1] positioned ~ ~0.94 ~ if entity @e[tag=zombie,dx=0,dy=0,dz=0]",
    "execute at @e[tag=zombie,limit=1] positioned ~ ~0.96 ~ if entity @e[tag=zombie,dx=0,dy=0,dz=0]",
    "data get entity @e[tag=zombie,limit=1] Age",
    "data get entity @e[tag=calf,limit=1] Age",
    "data get entity @e[tag=zombie,limit=1] variant",
    "data get entity @e[tag=tame,limit=1] Owner",
    "data get entity @e[tag=jockey,limit=1] Passengers[0].id",
    "data get entity @e[type=drowned,limit=1] Pos",
    "attribute @e[tag=wild,limit=1] minecraft:movement_speed get",
    "attribute @e[tag=zombie,limit=1] minecraft:movement_speed get",
    "attribute @e[tag=wild,limit=1] minecraft:knockback_resistance get",
];
const DISPENSE_SADDLE: &[&str] = &[
    r#"execute at @e[tag=hurt,limit=1] run setblock ~ ~ ~-1 minecraft:dispenser[facing=south]{Items:[{Slot:0b,id:"minecraft:saddle",count:1}]}"#,
    "execute at @e[tag=hurt,limit=1] run setblock ~ ~ ~-2 minecraft:redstone_block",
    "tick step 5",
    "data get entity @e[tag=hurt,limit=1] equipment",
];
const VARIANTS: &[&str] = &[
    "fillbiome ~-9 ~-2 ~-8 ~-6 ~2 ~-5 minecraft:warm_ocean",
    "summon zombie_nautilus ~-7 ~ ~-6",
    "summon zombie_nautilus ~-7 ~ ~6",
    "execute positioned ~-7 ~ ~-6 run data get entity @e[type=zombie_nautilus,limit=1,sort=nearest] variant",
    "execute positioned ~-7 ~ ~6 run data get entity @e[type=zombie_nautilus,limit=1,sort=nearest] variant",
    "execute positioned ~-7 ~ ~6 run data get entity @e[type=zombie_nautilus,limit=1,sort=nearest] PersistenceRequired",
    "kill @e[type=zombie_nautilus,tag=!zombie,tag=!jockey]",
];
const DRY_AND_EGG: &[&str] = &[
    r#"summon nautilus ~-13 ~ ~ {UUID:[I;9,9,1,10],Silent:1b,Air:-17s,Tags:["dry"]}"#,
    r#"execute positioned ~-13 ~ ~-6 run setblock ~ ~ ~-1 minecraft:dispenser[facing=south]{Items:[{Slot:0b,id:"minecraft:zombie_nautilus_spawn_egg",count:1,components:{"minecraft:zombie_nautilus/variant":"minecraft:warm"}}]}"#,
    "execute positioned ~-13 ~ ~-6 run setblock ~ ~ ~-2 minecraft:redstone_block",
];
const DRIED: &[&str] = &[
    "tick step 10",
    "execute if entity @e[tag=dry,nbt={Health:13.0f}]",
    "data get entity @e[tag=dry,limit=1] Air",
    "execute positioned ~-13 ~ ~-6 run data get entity @e[type=zombie_nautilus,limit=1,sort=nearest] variant",
    "kill @e[tag=dry]",
    "execute positioned ~-13 ~ ~-6 run kill @e[type=zombie_nautilus,limit=1,sort=nearest]",
];
const SLAIN: &[&str] = &["kill @e[tag=calf]", "kill @e[tag=zombie]", "tick step 25"];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=wild,limit=1] PersistenceRequired",
    "data get entity @e[tag=wild,limit=1] equipment",
    "data get entity @e[tag=wild,limit=1] leash",
    "data get entity @e[tag=angry,limit=1] leash",
    "data get entity @e[tag=angry,limit=1] PersistenceRequired",
    "data get entity @e[tag=jockey,limit=1] leash",
    "data get entity @e[tag=jockey,limit=1] PersistenceRequired",
    "data get entity @e[tag=tame,limit=1] equipment",
    "data get entity @e[tag=tame,limit=1] Health",
    "data get entity @e[tag=hurt,limit=1] Health",
    "data get entity @e[tag=hurt,limit=1] InLove",
    "data get entity @e[tag=lander,limit=1] equipment",
    "data get entity @e[tag=lander,limit=1] PersistenceRequired",
    "execute if entity @e[type=item]",
    "data get entity @s Inventory",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, reef)
}

fn reef(party: &mut Party<'_>) {
    alone(party);
    party.confirm_teleports(OPERATOR);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let mut school_ids = Vec::new();
    for summon in school() {
        school_ids.extend(commands(party, &[summon.as_str(), SYNC_STEP], SETTLE));
    }
    commands(party, SIZES, SETTLE);
    feed(party, &school_ids);
    equip(party, &school_ids);
    inventory(party, &school_ids);
    leash(party, &school_ids);
    ride(party, &school_ids);
    commands(party, DISPENSE_SADDLE, SETTLE);
    shear(party, &school_ids);
    variants(party);
    dry_and_egg(party);
    commands(party, SLAIN, SETTLE);
    commands(party, LOOKS, SETTLE);
}

fn feed(party: &mut Party<'_>, school: &[i32]) {
    party.step_for(
        OPERATOR,
        "offers the wild nautilus a cod",
        &[select(COD), use_on(school[WILD])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds the hurt nautilus a cod",
        &[use_on(school[HURT])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds it a cod bucket",
        &[select(COD_BUCKET), use_on(school[HURT])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers the healed nautilus a cod bucket",
        &[use_on(school[HURT])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds the baby a cod",
        &[select(COD), use_on(school[CALF])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds the tame zombie nautilus a pufferfish",
        &[select(PUFFERFISH), use_on(school[ZOMBIE])],
        SETTLE,
    );
}

fn equip(party: &mut Party<'_>, school: &[i32]) {
    party.step_for(
        OPERATOR,
        "offers the wild nautilus a saddle",
        &[select(SADDLE), use_on(school[WILD])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers the baby a saddle",
        &[use_on(school[CALF])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "saddles the tame nautilus under water",
        &[use_on(school[TAME])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "armors it",
        &[select(ARMOR), use_on(school[TAME])],
        SETTLE,
    );
}

fn leash(party: &mut Party<'_>, school: &[i32]) {
    party.step_for(
        OPERATOR,
        "leashes the wild nautilus",
        &[select(LEAD), use_on(school[WILD])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "tries to leash the angry one",
        &[use_on(school[ANGRY])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "tries to leash the drowned's mount",
        &[use_on(school[JOCKEY])],
        SETTLE,
    );
}

fn inventory(party: &mut Party<'_>, school: &[i32]) {
    party.step_for(
        OPERATOR,
        "sneaks onto the wild nautilus",
        &[select(EMPTY), sneak_on(school[WILD])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "opens the tame nautilus' inventory",
        &[sneak_on(school[TAME])],
        SETTLE,
    );
    party.session(OPERATOR).transcript.container = FIRST_MENU;
    click(
        party,
        OPERATOR,
        "shift-clicks the armor off",
        ARMOR_GEAR,
        0,
        ClickInput::QuickMove,
    );
    click(
        party,
        OPERATOR,
        "shift-clicks the saddle off",
        SADDLE_GEAR,
        0,
        ClickInput::QuickMove,
    );
    party.step_for(
        OPERATOR,
        "closes it",
        &[play::container_close(FIRST_MENU)],
        SETTLE,
    );
    commands(party, PUT_ARMOR_AWAY, SETTLE);
    party.step_for(
        OPERATOR,
        "saddles it again",
        &[select(SPARE_SADDLE), use_on(school[TAME])],
        SETTLE,
    );
}

fn jump() -> Vec<u8> {
    play::player_command_with(ANY_ENTITY, PlayerAction::StartRidingJump, DASH_POWER)
}

fn ride(party: &mut Party<'_>, school: &[i32]) {
    party.session(OPERATOR).transcript.refreshed_effect = Some(BREATH_OF_THE_NAUTILUS as i32);
    party.step_for(
        OPERATOR,
        "tries to ride the wild nautilus",
        &[select(EMPTY), use_on(school[WILD])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "rides the tame nautilus",
        &[use_on(school[TAME])],
        SETTLE,
    );
    commands(party, SEAT, SETTLE);
    party.step_for(OPERATOR, "dashes under water", &[jump()], DASH_SETTLE);
    commands(party, DASH_WAIT, SETTLE);
    let open = play::player_command_with(ANY_ENTITY, PlayerAction::OpenInventory, 0);
    party.step_for(
        OPERATOR,
        "opens the inventory while riding",
        &[open],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "closes it again",
        &[play::container_close(RIDDEN_MENU)],
        SETTLE,
    );
    commands(party, DISMOUNT, SETTLE);
    party.step_for(
        OPERATOR,
        "rides the bare zombie nautilus",
        &[use_on(school[ZOMBIE])],
        SETTLE,
    );
    commands(party, SEAT, SETTLE);
    party.step_for(
        OPERATOR,
        "tries to dash without a saddle",
        &[jump()],
        SETTLE,
    );
    commands(party, DISMOUNT, SETTLE);
    party.step_for(
        OPERATOR,
        "tries to ride the drowned's mount",
        &[use_on(school[JOCKEY])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "rides the nautilus on land",
        &[use_on(school[LANDER])],
        SETTLE,
    );
    commands(party, SEAT, SETTLE);
    party.step_for(OPERATOR, "dashes on land", &[jump()], DASH_SETTLE);
    commands(party, DASH_WAIT, SETTLE);
    commands(party, DISMOUNT, SETTLE);
}

fn shear(party: &mut Party<'_>, school: &[i32]) {
    commands(party, HOME, SETTLE);
    party.step_for(
        OPERATOR,
        "shears the tame nautilus",
        &[select(SHEARS), use_on(school[TAME])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "shears it again and so rides it",
        &[use_on(school[TAME])],
        SETTLE,
    );
    commands(party, DISMOUNT, SETTLE);
}

fn variants(party: &mut Party<'_>) {
    commands(party, VARIANTS, SETTLE);
}

fn dry_and_egg(party: &mut Party<'_>) {
    party.step_for(OPERATOR, "puts its hands away", &[select(EMPTY)], SETTLE);
    commands(party, DRY_AND_EGG, SETTLE);
    let transcript = &mut party.session(OPERATOR).transcript;
    transcript.attributes_last = true;
    commands(party, DRIED, SETTLE);
    let transcript = &mut party.session(OPERATOR).transcript;
    transcript.attributes_last = false;
}
