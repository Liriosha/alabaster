use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(600);
const COMMANDS: &[&str] = &[
    "setblock ~3 ~ ~ minecraft:chest{Items:[{Slot:0b,id:\"minecraft:diamond\",count:3}],CustomName:\"Box\"}",
    "tellraw @s {nbt:\"Items[0].id\",block:\"~3 ~ ~\"}",
    "tellraw @s {nbt:\"Items\",block:\"~3 ~ ~\"}",
    "tellraw @s {nbt:\"CustomName\",block:\"~3 ~ ~\",interpret:true}",
    "tellraw @s {nbt:\"Items\",block:\"~3 ~1 ~\"}",
    "tellraw @s {nbt:\"Items\",block:\"~3 ~ ~\",source:\"block\"}",
    "tellraw @s {nbt:\"x\",block:\"nope\"}",
    "tellraw @s {nbt:\"x\",block:\"1 2 3 4\"}",
    "tellraw @s {nbt:\"x\",block:\"~ ~\"}",
    "tellraw @s {nbt:\"x\",block:\"^ ^ ^1\"}",
    "tellraw @s {nbt:\"x\",block:5}",
    "setblock ~3 ~ ~ minecraft:air",
    "tellraw @s {text:\"a\",hover_event:{action:\"show_item\",id:\"minecraft:diamond\"}}",
    "tellraw @s {text:\"a\",hover_event:{action:\"show_item\",id:\"minecraft:diamond\",count:5,components:{\"minecraft:custom_name\":\"Shiny\",\"minecraft:enchantment_glint_override\":true}}}",
    "tellraw @s {text:\"a\",hover_event:{action:\"show_item\",id:\"minecraft:air\"}}",
    "tellraw @s {text:\"a\",hover_event:{action:\"show_item\",id:\"minecraft:nope\"}}",
    "tellraw @s {text:\"a\",hover_event:{action:\"show_item\",id:\"minecraft:stone\",count:0}}",
    "tellraw @s {text:\"a\",hover_event:{action:\"show_item\",id:\"minecraft:stone\",components:{\"minecraft:max_stack_size\":0}}}",
    "tellraw @s {text:\"a\",hover_event:{action:\"show_item\"}}",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "text-sources",
        &[(OPERATOR, read)],
    )
}

fn read(session: &mut Session) {
    for command in COMMANDS {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
}
