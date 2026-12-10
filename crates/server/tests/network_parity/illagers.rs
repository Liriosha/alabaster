use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self as console, step_ticks_in_phase, synced_command};
use super::farm::entity_kind;
use super::join::Session;
use super::mobs::use_on;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const ARENA: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty hard",
    "gamemode creative",
    "time set 18000",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
];
const SETTLE_TICKS: u64 = 2;
const DYING_TICKS: u64 = 25;
const SAVED: &str = r#"summon pillager 24.5 -60 -2.5 {NoAI:1b,UUID:[I;7,7,5,1],Rotation:[0f,0f],Tags:["packer"],Inventory:[{id:"minecraft:arrow",count:7},{id:"minecraft:white_banner",count:1}],patrol_target:[I;10,-60,20],PatrolLeader:1b,Patrolling:1b,Wave:2,CanJoinRaid:1b}"#;
const OTHERS: &[&str] = &[
    r#"summon vindicator 24.5 -60 0.5 {NoAI:1b,UUID:[I;7,7,5,2],Rotation:[0f,0f],Tags:["johnny"],Johnny:1b}"#,
    r#"summon vindicator 24.5 -60 2.5 {NoAI:1b,UUID:[I;7,7,5,3],Rotation:[0f,0f],Tags:["named"],CustomName:"Johnny"}"#,
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=packer,limit=1] Inventory",
    "data get entity @e[tag=packer,limit=1] CanPickUpLoot",
    "data get entity @e[tag=packer,limit=1] patrol_target",
    "data get entity @e[tag=packer,limit=1] PatrolLeader",
    "data get entity @e[tag=packer,limit=1] Wave",
    "data get entity @e[tag=packer,limit=1] CanJoinRaid",
    "data get entity @e[tag=johnny,limit=1] Johnny",
    "data get entity @e[tag=johnny,limit=1] CanPickUpLoot",
    "data get entity @e[tag=named,limit=1] Johnny",
    "data get entity @e[tag=named,limit=1] CustomName",
];
const HURTS: &[&str] = &[
    "damage @e[tag=packer,limit=1] 4 minecraft:magic",
    "damage @e[tag=johnny,limit=1] 30 minecraft:generic by @e[tag=packer,limit=1]",
    "data get entity @e[tag=packer,limit=1] Health",
    "data get entity @e[tag=johnny,limit=1] Health",
    "kill @e[type=!player]",
];
const TAGGED: &str =
    r#"summon vindicator 24.5 -60 0.5 {NoAI:1b,UUID:[I;7,7,5,4],Rotation:[0f,0f],Tags:["tagged"]}"#;
const TAG: &[&str] = &[r#"give @s minecraft:name_tag[custom_name="Johnny"]"#];
const RENAMED: &[&str] = &[
    "data get entity @e[tag=tagged,limit=1] Johnny",
    "data get entity @e[tag=tagged,limit=1] CustomName",
    "kill @e[type=!player]",
];
const DROPS: &[&str] = &["gamerule mob_drops true"];
const CAPTAINS: &[&str] = &[
    r#"summon pillager 24.5 -60 -2.5 {NoAI:1b,UUID:[I;7,7,5,5],Rotation:[0f,0f],Tags:["captain"],PatrolLeader:1b,equipment:{head:{id:"minecraft:white_banner",count:1,components:{"minecraft:banner_patterns":[{pattern:"minecraft:rhombus",color:"cyan"},{pattern:"minecraft:stripe_bottom",color:"light_gray"},{pattern:"minecraft:stripe_center",color:"gray"},{pattern:"minecraft:border",color:"light_gray"},{pattern:"minecraft:stripe_middle",color:"black"},{pattern:"minecraft:half_horizontal",color:"light_gray"},{pattern:"minecraft:circle",color:"light_gray"},{pattern:"minecraft:border",color:"black"}],"minecraft:tooltip_display":{hidden_components:["minecraft:banner_patterns"]},"minecraft:item_name":{translate:"block.minecraft.ominous_banner"},"minecraft:rarity":"uncommon"}}},drop_chances:{head:2.0f}}"#,
    r#"summon pillager 24.5 -60 2.5 {NoAI:1b,UUID:[I;7,7,5,6],Rotation:[0f,0f],Tags:["pretender"],PatrolLeader:1b,equipment:{head:{id:"minecraft:white_banner",count:1}},drop_chances:{head:2.0f}}"#,
];
const KILLS: &[&str] = &["kill @e[tag=captain]", "kill @e[tag=pretender]"];
const LOOT: &[&str] = &[
    r#"execute if entity @e[type=item,nbt={Item:{id:"minecraft:ominous_bottle"}}]"#,
    r#"execute if entity @e[type=item,nbt={Item:{components:{"minecraft:rarity":"uncommon"}}}]"#,
    "kill @e[type=!player]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "illagers",
        &[(OPERATOR, saved), (OPERATOR, renamed), (OPERATOR, captains)],
    )
}

fn saved(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, ARENA);
    let summoned = synced_command(session, SAVED, SETTLE);
    console::run(session, OTHERS);
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    console::run(session, LOOKS);
    console::run(session, HURTS);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn renamed(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, ARENA);
    console::run(session, TAG);
    let summoned = synced_command(session, TAGGED, SETTLE);
    let kind = entity_kind("minecraft:vindicator");
    let tagged = session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the vindicator was seen");
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    session.step("names a vindicator Johnny", &[use_on(tagged)], SETTLE);
    console::run(session, RENAMED);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn captains(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, ARENA);
    console::run(session, DROPS);
    let summoned = synced_command(session, CAPTAINS[0], SETTLE);
    console::run(session, &CAPTAINS[1..]);
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    console::run(session, KILLS);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    console::run(session, LOOT);
}
