use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{run, suggest};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use calcite_protocol::play;

pub const GROUP: &str = "place-features";
const LIGHT_SETTLES: Duration = Duration::from_secs(2);

const PLACES: &[&str] = &[
    "tick freeze",
    "place feature minecraft:nope",
    "place feature end_platform 20 -50 20",
    "place feature minecraft:end_gateway_return 30 -50 20",
    "data get block 30 -50 20",
    "place feature end_gateway_delayed 40 -50 20",
    "data get block 40 -50 20",
    "place feature end_podium_inactive 20 -50 32",
    "place feature end_podium_active 34 -50 34",
    "place feature freeze_top_layer",
    "place feature spring_lava_overworld 10 -62 10",
    "place feature end_spike 0 -60 0",
    "place feature end_platform 5000 -50 5000",
    "place feature end_platform",
    "setblock 50 -49 20 stone",
    "setblock 50 -51 20 stone",
    "place feature springs:trickle 50 -50 20",
    "execute if block 50 -50 20 water[level=15]",
    "setblock 54 -49 20 stone",
    "setblock 54 -51 20 stone",
    "place feature springs:seep 54 -50 20",
    "execute if block 54 -50 20 lava[level=5]",
    "setblock 58 -49 20 stone",
    "setblock 58 -51 20 stone",
    "place feature springs:odd 58 -50 20",
    "execute if block 58 -50 20 water[level=15]",
    "setblock 62 -49 20 stone",
    "setblock 62 -51 20 stone",
    "place feature springs:shallow 62 -50 20",
    "execute if block 62 -50 20 water[level=7]",
    r#"place feature {type:"minecraft:simple_block",to_place:{id:"minecraft:stone"}} 50 -50 26"#,
    "execute if block 50 -50 26 stone",
    r#"place feature {type:"minecraft:simple_block",to_place:{id:"minecraft:stone"}} 52 -50 26"#,
    "execute if block 52 -50 26 stone",
    r#"place feature {type:"minecraft:simple_block",to_place:{id:"minecraft:dandelion"}} 54 -50 26"#,
    r#"place feature {type:"minecraft:random_selector",features:[],default:{feature:{type:"minecraft:simple_block",to_place:{id:"minecraft:gold_block"}},placement:[{type:"minecraft:offset",x:0,y:1,z:0}]}} 56 -50 26"#,
    "execute if block 56 -49 26 gold_block",
    r#"place feature {type:"minecraft:random_selector",features:[],default:"springs:raised"} 62 -52 30"#,
    "execute if block 62 -52 30 obsidian",
    r#"place feature {type:"minecraft:random_selector",features:[],default:"minecraft:end_platform"} 62 -50 34"#,
    r#"place feature {type:"minecraft:sequence",features:[{feature:"minecraft:end_platform",placement:[]},{feature:{type:"minecraft:simple_block",to_place:{id:"minecraft:diamond_block"}},placement:[]}]} 70 -50 30"#,
    "execute if block 70 -50 30 diamond_block",
    "execute if block 70 -51 30 obsidian",
    r#"place feature {type:"minecraft:sequence",features:["minecraft:end_platform",{type:"minecraft:simple_block",to_place:{id:"minecraft:diamond_block"}}]} 70 -50 30"#,
    r#"place feature {type:"minecraft:random_selector",features:[],default:{feature:"minecraft:end_platform",placement:[{type:"minecraft:biome"}]}} 62 -50 38"#,
    r#"place feature {type:"minecraft:sequence",features:[{feature:{type:"minecraft:simple_block",to_place:{id:"minecraft:stone"}},placement:[]},{feature:"minecraft:end_platform",placement:[{type:"minecraft:biome"}]}]} 54 -50 26"#,
    "execute if block 54 -50 26 stone",
    r#"place feature {type:"minecraft:simple_block",to_place:{id:"minecraft:stone"}} 5000 -50 5000"#,
    "place feature {}",
    "place feature true",
    r#"place feature {type:"minecraft:nope"}"#,
    r#"place feature {type:"minecraft:simple_block"}"#,
    r#"place feature {type:"minecraft:simple_block",to_place:{id:"minecraft:nope"}}"#,
    r#"place feature {type:"minecraft:simple_block",to_place:{}}"#,
    r#"place feature {type:"minecraft:spring_feature",state:{},valid_blocks:[]}"#,
    r#"place feature {type:"minecraft:sequence",features:["minecraft:nope"]}"#,
    r#"place feature {type:"minecraft:random_selector",features:[],default:"minecraft:nope"}"#,
    "fill 50 -50 26 56 -49 26 air",
    "setblock 70 -50 30 air",
    "fill 50 -51 20 50 -49 20 air",
    "fill 54 -51 20 54 -49 20 air",
    "fill 58 -51 20 58 -49 20 air",
    "fill 62 -51 20 62 -49 20 air",
    "setblock 30 -50 20 air",
    "setblock 40 -50 20 air",
];
const DRAIN: &str = "tick step 40";
const RESAVE: &[&str] = &[
    "setblock 54 -50 20 stone",
    "setblock 54 -50 20 air",
    "tick unfreeze",
];
const SUGGESTIONS: &[&str] = &[
    "/place feature ",
    "/place feature minecraft:end_",
    "/place feature end_platform 1 2 ",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, place)])
}

fn place(session: &mut Session) {
    run(session, PLACES);
    session.step_ticks("drains the fluid ticks", &[play::chat_command(DRAIN)]);
    run(session, RESAVE);
    suggest(session, SUGGESTIONS);
    session.step("lets the light settle", &[], LIGHT_SETTLES);
}
