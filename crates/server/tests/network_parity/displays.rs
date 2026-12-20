use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{self, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::sight::punch;
use super::spawned::last_spawned;

const SETTLE: Duration = Duration::from_millis(1500);
const INTERACTION: &str = "minecraft:interaction";
const BLOCK: &str = "00000000-0000-0000-0000-000000000065";
const TURNED: &str = "00000000-0000-0000-0000-000000000066";
const SHEARED: &str = "00000000-0000-0000-0000-000000000067";
const FLAT: &str = "00000000-0000-0000-0000-000000000068";
const BROKEN: &str = "00000000-0000-0000-0000-000000000069";
const ITEM: &str = "00000000-0000-0000-0000-00000000006a";
const TEXT: &str = "00000000-0000-0000-0000-00000000006b";
const LABEL: &str = "00000000-0000-0000-0000-000000000070";
const SUNK: &str = "00000000-0000-0000-0000-00000000006e";
const VOID_TICKS: u64 = 3;
const ADVANCEMENTS: [&str; 3] = ["hit", "sourced_hit", "used"];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 0.5 -60 0.5 0 0",
    "scoreboard objectives add points dummy",
    "scoreboard players set @s points 7",
    "tick freeze",
];

const DISPLAYS: &[&str] = &[
    r#"summon minecraft:block_display 2.5 -59 2.5 {UUID:[I;0,0,0,101],block_state:{id:"minecraft:oak_stairs",properties:{facing:"east",half:"top"}},transformation:{translation:[0.5f,1f,-0.25f],left_rotation:[0f,0f,1f,1f],scale:[2f,0.5f,1f],right_rotation:{angle:1.5f,axis:[0f,1f,0f]}},billboard:"vertical",brightness:{block:7,sky:12},view_range:0.5f,shadow_radius:1.5f,shadow_strength:0.25f,width:2f,height:3f,glow_color_override:16711680,interpolation_duration:20,start_interpolation:-1,teleport_duration:80,Glowing:1b}"#,
    r#"summon minecraft:block_display 4.5 -59 2.5 {UUID:[I;0,0,0,102],block_state:"minecraft:stone",transformation:[1f,0f,0f,2f,0f,0f,-1.5f,0.5f,0f,2f,0f,-1f,0f,0f,0f,1f]}"#,
    r#"summon minecraft:block_display 6.5 -59 2.5 {UUID:[I;0,0,0,103],transformation:[1f,0.5f,0f,3f,0.25f,1f,0.3f,-4f,0f,0.1f,2f,5f,0f,0f,0f,2f]}"#,
    r#"summon minecraft:block_display 8.5 -59 2.5 {UUID:[I;0,0,0,104],block_state:{id:"minecraft:oak_log"},transformation:[0f,0f,0f,0f,0f,1f,0f,0f,0f,0f,1f,0f,0f,0f,0f,1f]}"#,
    r#"summon minecraft:block_display -2.5 -59 2.5 {UUID:[I;0,0,0,105],block_state:"minecraft:nothing",transformation:{translation:[1f,2f],left_rotation:[0f,0f,0f,1f],scale:[1f,1f,1f],right_rotation:[0f,0f,0f,1f]},billboard:"sideways",brightness:{block:16,sky:0},teleport_duration:-4}"#,
    r#"summon minecraft:item_display 2.5 -59 4.5 {UUID:[I;0,0,0,106],item:{id:"minecraft:diamond_sword",count:1,components:{"minecraft:custom_name":"Blade"}},item_display:"gui",transformation:{translation:[0f,0f,0f],left_rotation:{angle:-0.5f,axis:[1f,0f,0f]},scale:[1f,1f,1f],right_rotation:[1f,2f,3f,4f]},billboard:"center"}"#,
    r#"summon minecraft:text_display 4.5 -59 4.5 {UUID:[I;0,0,0,107],text:{text:"Hi ",color:"gold",extra:[{selector:"@p"},{text:" has "},{score:{name:"@p",objective:"points"}}]},line_width:120,text_opacity:-56b,background:-16777216,shadow:1b,see_through:1b,default_background:1b,alignment:"left",billboard:"horizontal"}"#,
    r#"summon minecraft:text_display 6.5 -59 4.5 {UUID:[I;0,0,0,112],CustomName:"Label",text:["",{selector:"@s"}," of ",{selector:"@e[type=minecraft:text_display,sort=nearest]"}]}"#,
];

const READS: &[&str] = &[BLOCK, TURNED, SHEARED, FLAT, BROKEN, ITEM, TEXT, LABEL];

const EDITS: &[&str] = &[
    r#"data merge entity 00000000-0000-0000-0000-000000000065 {start_interpolation:0,interpolation_duration:20,block_state:"minecraft:glass",brightness:{block:0,sky:15}}"#,
    r#"data get entity 00000000-0000-0000-0000-000000000065"#,
    r#"data merge entity 00000000-0000-0000-0000-000000000065 {width:2f}"#,
    r#"data modify entity 00000000-0000-0000-0000-000000000066 transformation.scale set value [3f,3f,3f]"#,
    r#"data get entity 00000000-0000-0000-0000-000000000066 transformation"#,
    r#"data remove entity 00000000-0000-0000-0000-000000000065 brightness"#,
    r#"data get entity 00000000-0000-0000-0000-000000000065 brightness"#,
    r#"item replace entity 00000000-0000-0000-0000-00000000006a contents with minecraft:stone 3"#,
    r#"data get entity 00000000-0000-0000-0000-00000000006a item"#,
    r#"item replace entity 00000000-0000-0000-0000-00000000006a container.1 with minecraft:stone"#,
    r#"execute if items entity 00000000-0000-0000-0000-00000000006a contents minecraft:stone"#,
    r#"item replace entity 00000000-0000-0000-0000-00000000006a contents with minecraft:air"#,
    r#"data merge entity 00000000-0000-0000-0000-00000000006a {item_display:"upside_down"}"#,
    r#"data get entity 00000000-0000-0000-0000-00000000006a"#,
    r#"item replace entity 00000000-0000-0000-0000-000000000065 contents with minecraft:stone"#,
    r#"data merge entity 00000000-0000-0000-0000-00000000006b {text:{selector:"@s"},alignment:"right",shadow:0b}"#,
    r#"data get entity 00000000-0000-0000-0000-00000000006b"#,
    r#"data merge entity 00000000-0000-0000-0000-00000000006b {alignment:"center",text:"plain",line_width:50,CustomName:"Sign"}"#,
    r#"data get entity 00000000-0000-0000-0000-00000000006b"#,
    r#"damage 00000000-0000-0000-0000-00000000006b 4"#,
    r#"summon minecraft:block_display 0.5 -200 0.5 {UUID:[I;0,0,0,110]}"#,
];

const CLICKABLE: &[&str] = &[
    r#"summon minecraft:interaction 0.5 -60 3.5 {UUID:[I;0,0,0,108],width:2f,height:1.5f,response:1b}"#,
    r#"summon minecraft:interaction 0.5 -60 -2.5 {UUID:[I;0,0,0,109],attack:{player:[I;1,2,3,4],timestamp:5L},interaction:{player:[I;1,2,3,4]}}"#,
    r#"data get entity 00000000-0000-0000-0000-00000000006c"#,
    r#"data get entity 00000000-0000-0000-0000-00000000006d"#,
    r#"execute as 00000000-0000-0000-0000-00000000006d on attacker run tellraw @a "an absent attacker""#,
    r#"execute as 00000000-0000-0000-0000-00000000006c on attacker run tellraw @a "no attacker yet""#,
    r#"execute as 00000000-0000-0000-0000-00000000006c on target run tellraw @a "no target yet""#,
    r#"execute as 00000000-0000-0000-0000-00000000006c at @s anchored eyes positioned ^ ^ ^ run summon minecraft:marker ~ ~ ~ {UUID:[I;0,0,0,111]}"#,
    r#"data get entity 00000000-0000-0000-0000-00000000006f Pos"#,
    r#"execute positioned 1.4 -59 3.5 if entity @e[type=minecraft:interaction,dx=0,dy=0,dz=0]"#,
    r#"execute positioned 1.6 -59 3.5 if entity @e[type=minecraft:interaction,dx=0,dy=0,dz=0]"#,
    r#"execute positioned 0.5 -58.4 3.5 if entity @e[type=minecraft:interaction,dx=0,dy=0,dz=0]"#,
];

const ASKED: &[&str] = &[
    r#"execute as 00000000-0000-0000-0000-00000000006c on attacker run tellraw @a ["attacked by ",{"selector":"@s"}]"#,
    r#"execute as 00000000-0000-0000-0000-00000000006c on target run tellraw @a ["used by ",{"selector":"@s"}]"#,
    r#"execute as 00000000-0000-0000-0000-00000000006d on attacker run tellraw @a ["attacked by ",{"selector":"@s"}]"#,
    r#"execute as 00000000-0000-0000-0000-00000000006d on target run tellraw @a ["used by ",{"selector":"@s"}]"#,
    r#"execute if data entity 00000000-0000-0000-0000-00000000006c attack.timestamp"#,
    r#"execute if data entity 00000000-0000-0000-0000-00000000006c interaction.timestamp"#,
    r#"execute if data entity 00000000-0000-0000-0000-00000000006d attack.timestamp"#,
    r#"execute if data entity 00000000-0000-0000-0000-00000000006d interaction.timestamp"#,
];

const RESIZED: &[&str] = &[
    r#"data merge entity 00000000-0000-0000-0000-00000000006c {width:0.5f,height:3f,response:0b}"#,
    r#"data get entity 00000000-0000-0000-0000-00000000006c width"#,
    r#"execute positioned 1.4 -59 3.5 if entity @e[type=minecraft:interaction,dx=0,dy=0,dz=0]"#,
    r#"execute positioned 0.5 -57.5 3.5 if entity @e[type=minecraft:interaction,dx=0,dy=0,dz=0]"#,
    r#"damage 00000000-0000-0000-0000-00000000006c 4"#,
    r#"ride 00000000-0000-0000-0000-00000000006a mount 00000000-0000-0000-0000-00000000006c"#,
    r#"execute as 00000000-0000-0000-0000-00000000006a on vehicle run tellraw @a ["rides ",{"selector":"@s"}]"#,
    r#"kill 00000000-0000-0000-0000-00000000006c"#,
    r#"kill @e[type=!minecraft:player]"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "displays",
        &[(OPERATOR, displays)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn displays(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SETUP);
    for command in DISPLAYS {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    for uuid in READS {
        run(session, &format!("data get entity {uuid}"));
    }
    for command in EDITS {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    step_ticks_at_once(session, VOID_TICKS);
    run(session, &format!("execute if entity {SUNK}"));
    clicks(session);
}

fn clicks(session: &mut Session) {
    run(session, CLICKABLE[0]);
    let answering = last_spawned(session, INTERACTION);
    run(session, CLICKABLE[1]);
    let quiet = last_spawned(session, INTERACTION);
    commands::run(session, &CLICKABLE[2..]);
    let use_on = |entity: i32| {
        play::interact(&play::InteractRequest {
            entity,
            hand: 0,
            location: [0.0, 0.5, 0.0],
            secondary: false,
        })
    };
    session.step(
        "attacks the interaction that responds",
        &[play::attack(answering), punch()],
        SETTLE,
    );
    commands::check_granted(session, "clicks", &ADVANCEMENTS);
    session.step(
        "uses the interaction that responds",
        &[use_on(answering)],
        SETTLE,
    );
    commands::check_granted(session, "clicks", &ADVANCEMENTS);
    session.step(
        "attacks the interaction that doesn't respond",
        &[play::attack(quiet)],
        SETTLE,
    );
    commands::check_granted(session, "clicks", &ADVANCEMENTS);
    session.step(
        "uses the interaction that doesn't respond",
        &[use_on(quiet)],
        SETTLE,
    );
    commands::check_granted(session, "clicks", &ADVANCEMENTS);
    commands::run(session, ASKED);
    run(
        session,
        r#"data merge entity 00000000-0000-0000-0000-00000000006c {attack:{player:[I;1,2,3,4],timestamp:5L},interaction:{player:[I;1,2,3,4],timestamp:6L}}"#,
    );
    run(session, "gamemode spectator");
    session.step(
        "a spectator uses the interaction",
        &[use_on(answering)],
        SETTLE,
    );
    session.step(
        "a spectator attacks the interaction",
        &[play::attack(answering)],
        SETTLE,
    );
    run(session, "gamemode survival");
    run(
        session,
        "data get entity 00000000-0000-0000-0000-00000000006c attack",
    );
    run(
        session,
        "data get entity 00000000-0000-0000-0000-00000000006c interaction",
    );
    commands::run(session, RESIZED);
}
