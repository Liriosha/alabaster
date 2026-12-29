use std::time::Duration;

use calcite_protocol::play::{self, ClickInput, ContainerClick, PlayerAction};

use super::boats::{run, summon, use_on};
use super::join::Session;

const SETTLE: Duration = Duration::from_millis(1500);
const APPLES: i16 = 3;
const HOTBAR: i16 = 54;

fn click(session: &mut Session, label: &str, slot: i16) {
    let packet = play::container_click(&ContainerClick {
        container: session.transcript.container,
        state_id: session.transcript.state_id,
        slot,
        button: 0,
        input: ClickInput::Pickup,
        changed: Vec::new(),
        carried: None,
    });
    session.step(label, &[packet], SETTLE);
}

fn close(session: &mut Session, label: &str) {
    let container = session.transcript.container;
    session.step(label, &[play::container_close(container)], SETTLE);
}

fn show_items(session: &mut Session, tag: &str) {
    run(
        session,
        &format!(r#"tellraw @s {{"nbt":"Items","entity":"@e[tag={tag},limit=1]"}}"#),
    );
}

pub fn chests(session: &mut Session) {
    session.transcript.scattered_drops = true;
    run(session, "clear");
    run(session, "tp @s 0.5 -60 -0.5 180 0");
    let stocked = summon(
        session,
        "oak_chest_boat",
        r#"0.0 -60 -3.0 {Tags:["stocked"],UUID:[I;1,2,3,4],Rotation:[180f,0f],CustomName:"Hold",Items:[{Slot:3b,id:"minecraft:apple",count:5}]}"#,
    );
    session.step(
        "opens the chest while sneaking",
        &[use_on(stocked, true)],
        SETTLE,
    );
    click(session, "takes the apples", APPLES);
    click(session, "puts them in the hotbar", HOTBAR);
    close(session, "closes the chest");
    show_items(session, "stocked");
    run(session, "ride @s mount @e[tag=stocked,limit=1]");
    session.step(
        "opens the chest by the inventory key aboard",
        &[play::player_command(0, PlayerAction::OpenInventory)],
        SETTLE,
    );
    close(session, "closes the chest aboard");
    run(session, "ride @s dismount");
    run(session, "tp @s 0.5 -60 -0.5 180 0");
    session.step("opens the chest again", &[use_on(stocked, true)], SETTLE);
    click(session, "takes the apples back", HOTBAR);
    click(session, "puts them in the chest", 0);
    run(session, "kill @e[tag=stocked]");
    run(session, "tellraw @s {\"text\":\"spilled\"}");
    run(
        session,
        r#"tellraw @s {"nbt":"Item","entity":"@e[type=item]"}"#,
    );
    run(session, "kill @e[type=item]");
    let looted = summon(
        session,
        "spruce_chest_boat",
        r#"0.0 -60 -3.0 {Tags:["looted"],UUID:[I;1,2,3,5],LootTable:"minecraft:chests/simple_dungeon",LootTableSeed:42L}"#,
    );
    session.step("opens a chest with loot", &[use_on(looted, true)], SETTLE);
    close(session, "closes the looted chest");
    show_items(session, "looted");
    run(session, "kill @e[tag=looted]");
    run(session, "kill @e[type=item]");
    summon(
        session,
        "birch_chest_boat",
        r#"0.0 -60 -3.0 {Tags:["sealed"],LootTable:"minecraft:chests/simple_dungeon",LootTableSeed:7L}"#,
    );
    run(session, "kill @e[tag=sealed]");
    run(
        session,
        r#"tellraw @s {"nbt":"Item","entity":"@e[type=item]"}"#,
    );
    run(session, "kill @e[type=item]");
}
