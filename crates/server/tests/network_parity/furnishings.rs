use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_data::packets::play::clientbound as play_out;
use calcite_protocol::play;

use super::commands::run;
use super::frames::{flip_bulbs, open_portal, stack_candles, uproot_seagrass};
use super::interaction::{MAIN_HAND, OFF_HAND, Sequence};
use super::join::Session;
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const SIDE: f32 = 0.5;
const KNOCKBACK: Duration = Duration::from_millis(1500);
const TOP_LEFT: [f32; 3] = [0.8, 0.75, 0.0];
const BOTTOM_RIGHT: [f32; 3] = [0.2, 0.25, 0.0];
const SETTLE_PUSHED: &str = "tp @s 10.5 -60 15.5 180 60";
const SHERDS: &str =
    "{sherds:{back:\"minecraft:arms_up_pottery_sherd\",front:\"minecraft:skull_pottery_sherd\"}}";

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "fill 4 -60 4 4 -59 4 stone",
    "tp @s 4.5 -58 4.5 0 60",
    "setblock 4 -60 6 respawn_anchor",
    "setblock 2 -60 6 beehive[facing=north,honey_level=5]",
    "setblock 6 -60 6 bee_nest[facing=north,honey_level=5]",
    "setblock 6 -61 6 campfire",
    "setblock 3 -60 7 chiseled_bookshelf[facing=north]",
    "setblock 3 -60 8 comparator[facing=north]",
    "setblock 5 -60 7 decorated_pot",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "furnishings",
        &[(OPERATOR, use_furnishings)],
    )
}

fn hold(session: &mut Session, item: &str) {
    run(
        session,
        &[&format!(
            "item replace entity @s weapon.mainhand with {item}"
        )],
    );
}

fn use_on(session: &mut Session, operator: &Sequence, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[operator.place_beside(pos, Direction::North, SIDE)],
        STEP,
    );
}

fn use_furnishings(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let operator = Sequence::default();
    run(session, SETUP);
    charge_anchor(session, &operator);
    harvest_hives(session, &operator);
    shelve_books(session, &operator);
    fill_pots(session, &operator);
    cook_on_campfire(session, &operator);
    open_portal(session, &operator);
    stack_candles(session, &operator);
    flip_bulbs(session);
    uproot_seagrass(session);
    blow_up_anchor(session, &operator);
}

fn blow_up_anchor(session: &mut Session, operator: &Sequence) {
    run(
        session,
        &[
            "tick freeze",
            "gamemode creative",
            "setblock 10 -60 17 respawn_anchor[charges=1]",
            "setblock 10 -59 17 water",
            "item replace entity @s weapon.mainhand with air",
        ],
    );
    use_on(
        session,
        operator,
        "blows up a charged anchor under water",
        [10, -60, 17],
    );
    session.listen("the knockback dies down", KNOCKBACK);
    run(session, &[SETTLE_PUSHED]);
}

fn charge_anchor(session: &mut Session, operator: &Sequence) {
    let anchor = [4, -60, 6];
    hold(session, "glowstone 2");
    use_on(session, operator, "charges the anchor", anchor);
    use_on(session, operator, "charges it again", anchor);
    run(
        session,
        &[
            "item replace entity @s weapon.mainhand with air",
            "item replace entity @s weapon.offhand with glowstone",
        ],
    );
    session.step(
        "passes to the off hand",
        &[operator.place_beside(anchor, Direction::North, SIDE)],
        STEP,
    );
    let cursor = [0.5, SIDE, 0.0];
    session.step(
        "charges from the off hand",
        &[operator.click(OFF_HAND, anchor, Direction::North, cursor)],
        STEP,
    );
}

fn cook_on_campfire(session: &mut Session, operator: &Sequence) {
    let campfire = [3, -60, 5];
    run(session, &["setblock 3 -60 5 campfire"]);
    hold(session, "beef 2");
    use_on(session, operator, "puts beef on the campfire", campfire);
    hold(session, "stick");
    use_on(session, operator, "can't cook a stick", campfire);
    hold(session, "iron_shovel");
    use_on(session, operator, "douses the campfire", campfire);
    use_on(session, operator, "finds it out", campfire);
    hold(session, "flint_and_steel");
    use_on(session, operator, "lights the campfire", campfire);
    run(
        session,
        &[
            "tick freeze",
            "setblock 3 -60 5 campfire{Items:[{Slot:1b,id:\"minecraft:beef\",count:1}],CookingTimes:[I;0,599,0,0],CookingTotalTimes:[I;0,600,0,0]}",
        ],
    );
    session.awaiting(
        "cooks the beef",
        &[play::chat_command("tick step 1")],
        drops,
        STEP,
    );
    run(session, &["tick unfreeze"]);
}

const SCATTERED_ADD_ENTITY: &str = "add_entity ";

fn drops(entry: &str) -> bool {
    entry.starts_with(SCATTERED_ADD_ENTITY)
        || entry.starts_with(&hex(&[play_out::ADD_ENTITY as u8]))
}

fn harvest_hives(session: &mut Session, operator: &Sequence) {
    let (hive, nest) = ([2, -60, 6], [6, -60, 6]);
    hold(session, "shears");
    use_on(session, operator, "shears a full hive", hive);
    use_on(session, operator, "finds the hive empty", hive);
    hold(session, "glass_bottle 2");
    use_on(session, operator, "bottles a smoked nest", nest);
    run(
        session,
        &[
            "gamemode creative",
            "setblock 2 -60 6 beehive[facing=north,honey_level=5]",
        ],
    );
    use_on(session, operator, "bottles honey in creative", hive);
    run(
        session,
        &["setblock 2 -60 6 beehive[facing=north,honey_level=3]"],
    );
    session.step(
        "breaks a honeyed hive in creative",
        &[operator.start(hive)],
        STEP,
    );
    run(session, &["setblock 2 -60 6 beehive[facing=north]"]);
    session.step(
        "breaks an empty hive in creative",
        &[operator.start(hive)],
        STEP,
    );
    run(
        session,
        &[
            "gamemode survival",
            "setblock 2 -60 6 beehive[facing=north,honey_level=2]",
        ],
    );
    hold(session, "netherite_axe[enchantments={efficiency:5}]");
    session.step("mines a hive", &[operator.start(hive)], STEP);
}

fn shelve_books(session: &mut Session, operator: &Sequence) {
    let shelf = [3, -60, 7];
    let click = |cursor: [f32; 3]| operator.click(MAIN_HAND, shelf, Direction::North, cursor);
    hold(session, "book 2");
    session.step("shelves a book", &[click(TOP_LEFT)], STEP);
    session.step("takes the book back with another", &[click(TOP_LEFT)], STEP);
    hold(session, "enchanted_book");
    session.step("shelves an enchanted book", &[click(BOTTOM_RIGHT)], STEP);
    hold(session, "stick");
    session.step("finds no room for a stick", &[click(BOTTOM_RIGHT)], STEP);
    session.step(
        "misses from the side",
        &[operator.place_beside(shelf, Direction::East, SIDE)],
        STEP,
    );
    hold(session, "air");
    session.step("takes the enchanted book", &[click(BOTTOM_RIGHT)], STEP);
    session.step("finds an empty slot", &[click(BOTTOM_RIGHT)], STEP);
    run(session, &["tick step 4"]);
}

fn fill_pots(session: &mut Session, operator: &Sequence) {
    let pot = [5, -60, 7];
    hold(session, "dirt 3");
    use_on(session, operator, "puts dirt in the pot", pot);
    use_on(session, operator, "puts more dirt in", pot);
    hold(session, "stone");
    use_on(session, operator, "can't put stone in", pot);
    hold(session, "air");
    use_on(session, operator, "taps the pot", pot);
    run(
        session,
        &[
            &format!("setblock 5 -60 8 decorated_pot[cracked=true]{SHERDS}"),
            "loot give @s mine 5 -60 8 iron_pickaxe",
            &format!("setblock 5 -60 8 decorated_pot{SHERDS}"),
            "loot give @s mine 5 -60 8 iron_pickaxe",
        ],
    );
    hold(session, "iron_pickaxe");
    session.step("shatters a pot", &[operator.start(pot)], STEP);
}
