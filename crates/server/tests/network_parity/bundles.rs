use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{
    self, ActionRequest, ClickInput, ItemAction, MovePlayer, UseItemRequest,
};

use super::clicks::{Click, click, clicks, container_clicks};
use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;
use ClickInput::Pickup;

pub const GROUP: &str = "bundles";
const PRIMARY: i8 = 0;
const SECONDARY: i8 = 1;
const LOOKING_DOWN: [f32; 2] = [0.0, 90.0];
const EMPTYING: Duration = Duration::from_millis(600);
const BURNING: Duration = Duration::from_millis(2500);

const CHEST: [i32; 3] = [2, -60, 0];
const TOP: [f32; 3] = [0.5, 1.0, 0.5];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 -90 0",
    "clear",
    "item replace entity @s hotbar.0 with bundle",
    "item replace entity @s hotbar.1 with stone 40",
    r#"item replace entity @s hotbar.2 with bundle[bundle_contents=[{id:"minecraft:apple",count:3},{id:"minecraft:diamond_sword"}]]"#,
    "item replace entity @s inventory.0 with ender_pearl 16",
    "item replace entity @s inventory.1 with shulker_box",
    r#"item replace entity @s inventory.2 with bundle[bundle_contents=[{id:"minecraft:feather",count:8}]]"#,
    "item replace entity @s inventory.3 with oak_log 2",
    "scoreboard objectives add used minecraft.used:minecraft.bundle",
    "scoreboard objectives setdisplay sidebar used",
];

const INVENTORY_CLICKS: &[Click] = &[
    click("pick up stone", 37, PRIMARY, Pickup, &[], ""),
    click("stone into the bundle", 36, PRIMARY, Pickup, &[], ""),
    click("take the stone back out", 36, SECONDARY, Pickup, &[], ""),
    click("put the stone down", 20, PRIMARY, Pickup, &[], ""),
    click("pick up the bundle", 36, PRIMARY, Pickup, &[], ""),
    click("bundle takes the stone", 20, PRIMARY, Pickup, &[], ""),
    click("bundle takes some pearls", 9, PRIMARY, Pickup, &[], ""),
    click(
        "bundle drops pearls in a slot",
        21,
        SECONDARY,
        Pickup,
        &[],
        "",
    ),
    click(
        "bundle refuses the shulker box",
        10,
        PRIMARY,
        Pickup,
        &[],
        "",
    ),
    click("bundle into a bundle", 11, PRIMARY, Pickup, &[], ""),
    click("bundle onto an empty slot", 22, PRIMARY, Pickup, &[], ""),
    click("pick up logs", 12, PRIMARY, Pickup, &[], ""),
    click("log into the grid", 1, SECONDARY, Pickup, &[], ""),
    click("logs into the full bundle", 22, PRIMARY, Pickup, &[], ""),
    click("take the log back out", 22, SECONDARY, Pickup, &[], ""),
    click("log back", 12, PRIMARY, Pickup, &[], ""),
    click("take the inner bundle out", 22, SECONDARY, Pickup, &[], ""),
    click("put the inner bundle down", 23, PRIMARY, Pickup, &[], ""),
];

const SELECTED_CLICKS: &[Click] = &[
    click("take the selected sword", 38, SECONDARY, Pickup, &[], ""),
    click("put the sword down", 24, PRIMARY, Pickup, &[], ""),
];

const CHEST_CLICKS: &[Click] = &[
    click("pick up the feather bundle", 41, PRIMARY, Pickup, &[], ""),
    click("feathers into the chest", 0, SECONDARY, Pickup, &[], ""),
    click("bundle takes them back", 0, PRIMARY, Pickup, &[], ""),
    click("bundle back in the inventory", 41, PRIMARY, Pickup, &[], ""),
];

const LAVA: &[&str] = &[
    "setblock 4 -60 4 lava",
    r#"summon item 4.5 -59.8 4.5 {Item:{id:"minecraft:bundle",components:{"minecraft:bundle_contents":[{id:"minecraft:stone",count:2},{id:"minecraft:dirt"}]}}}"#,
    r#"summon item 4.5 -59.8 4.5 {Item:{id:"minecraft:shulker_box",components:{"minecraft:container":[{slot:3,item:{id:"minecraft:gold_ingot",count:4}}]}}}"#,
    r#"summon item 4.5 -59.8 4.5 {Item:{id:"minecraft:stick",components:{"minecraft:container":[{slot:0,item:{id:"minecraft:emerald"}}]}}}"#,
];

fn look_down(session: &mut Session) {
    let movement = MovePlayer {
        position: None,
        rotation: Some(LOOKING_DOWN),
        on_ground: true,
        horizontal_collision: false,
    };
    session.step(
        "look down",
        &[play::move_player(&movement), play::client_tick_end()],
        STEP,
    );
}

fn empty_held_bundle(session: &mut Session, hand: &Sequence) {
    let use_item = play::use_item(&UseItemRequest {
        hand: 0,
        sequence: hand.next(),
        yaw: LOOKING_DOWN[0],
        pitch: LOOKING_DOWN[1],
    });
    session.step(
        "empty the held bundle",
        &[play::set_carried_item(2), use_item],
        EMPTYING,
    );
    let release = ActionRequest {
        action: ItemAction::ReleaseUseItem,
        position: 0,
        direction: 0,
        sequence: 0,
    };
    session.step("stop emptying", &[play::player_action(&release)], STEP);
    run(session, &["kill @e[type=item]"]);
}

fn bundling(session: &mut Session) {
    let hand = Sequence::default();
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    clicks(session, INVENTORY_CLICKS);
    session.step(
        "select the sword",
        &[play::bundle_item_selected(38, 1)],
        STEP,
    );
    clicks(session, SELECTED_CLICKS);
    session.step(
        "select past the end",
        &[play::bundle_item_selected(38, 7)],
        STEP,
    );
    session.step(
        "select an empty slot",
        &[play::bundle_item_selected(30, 0)],
        STEP,
    );
    session.step("close inventory", &[play::container_close(0)], STEP);
    look_down(session);
    empty_held_bundle(session, &hand);
    run(
        session,
        &[
            "setblock 2 -60 0 chest[facing=west]",
            "data get entity @s Inventory",
        ],
    );
    session.step(
        "open the chest",
        &[hand.click(MAIN_HAND, CHEST, Direction::Up, TOP)],
        STEP,
    );
    container_clicks(session, CHEST_CLICKS);
    session.step(
        "close the chest",
        &[play::container_close(session.transcript.container)],
        STEP,
    );
    run(session, LAVA);
    session.step("contents burn", &[], BURNING);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, bundling)],
    )
}
