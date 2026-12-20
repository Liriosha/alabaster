use std::net::SocketAddr;

use calcite_data::Direction;

use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const MIDDLE: f32 = 0.5;
const LOW: f32 = 0.25;
const RIM: f32 = 0.9;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "fill 4 -60 4 4 -59 4 stone",
    "tp @s 4.5 -58 4.5 0 60",
    "setblock 4 -60 6 note_block",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "block-uses",
        &[(OPERATOR, play_notes)],
    )
}

fn play_notes(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    let note = [4, -60, 6];
    run(session, SETUP);
    session.step(
        "tunes the note block",
        &[operator.place_beside(note, Direction::North, MIDDLE)],
        STEP,
    );
    session.step(
        "tunes it again",
        &[operator.place_beside(note, Direction::North, MIDDLE)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with zombie_head"],
    );
    run(session, &["setblock 4 -59 6 zombie_head"]);
    session.step(
        "tunes it holding a head",
        &[operator.place_beside(note, Direction::North, MIDDLE)],
        STEP,
    );
    session.step(
        "hits the note block",
        &[operator.start(note), operator.abort(note)],
        STEP,
    );
    run(
        session,
        &[
            "setblock 4 -59 6 air",
            "item replace entity @s weapon.mainhand with air",
        ],
    );
    session.step(
        "hits the bare note block",
        &[operator.start(note), operator.abort(note)],
        STEP,
    );
    eat_cakes(session, &operator);
    ring_bells(session, &operator);
    pot_flowers(session, &operator);
    pick_berries(session, &operator);
    use_technical_blocks(session, &operator);
}

fn use_technical_blocks(session: &mut Session, operator: &Sequence) {
    let (light, piston, statue, waxed) = ([0, -60, 10], [1, -60, 10], [-1, -60, 10], [2, -60, 10]);
    let click = |operator: &Sequence, pos| {
        operator.click(MAIN_HAND, pos, Direction::South, [0.5, 0.5, 1.0])
    };
    run(
        session,
        &[
            "gamemode survival",
            "tp @s 0.5 -60 12.5 180 30",
            "item replace entity @s weapon.mainhand with light",
            "setblock 0 -60 10 light[level=15]",
            "setblock 1 -60 10 moving_piston",
            "setblock -1 -60 10 copper_golem_statue[facing=south]",
            "setblock 2 -60 10 waxed_exposed_copper_golem_statue[facing=south]",
        ],
    );
    session.step(
        "can't change the light in survival",
        &[click(operator, light)],
        STEP,
    );
    run(session, &["gamemode creative"]);
    session.step("turns the light down", &[click(operator, light)], STEP);
    session.step("turns it again", &[click(operator, light)], STEP);
    run(
        session,
        &["item replace entity @s weapon.mainhand with air"],
    );
    session.step(
        "clears a moving piston without its block entity",
        &[click(operator, piston)],
        STEP,
    );
    session.step(
        "poses the copper golem statue",
        &[click(operator, statue)],
        STEP,
    );
    session.step("poses it again", &[click(operator, statue)], STEP);
    run(
        session,
        &["item replace entity @s weapon.mainhand with stick"],
    );
    session.step(
        "poses the waxed statue holding a stick",
        &[click(operator, waxed)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with iron_axe"],
    );
    session.step(
        "can't pose the waxed statue with an axe",
        &[click(operator, waxed)],
        STEP,
    );
    run(
        session,
        &["data get block -1 -60 10", "data get block 1 -60 10"],
    );
}

fn pick_berries(session: &mut Session, operator: &Sequence) {
    let vines = [6, -59, 5];
    let bush = [5, -60, 5];
    run(
        session,
        &[
            "gamemode survival",
            "item replace entity @s weapon.mainhand with air",
            "setblock 6 -58 5 stone",
            "setblock 6 -59 5 cave_vines[berries=true]",
            "setblock 5 -60 5 sweet_berry_bush[age=3]",
        ],
    );
    session.step(
        "picks glow berries",
        &[operator.place_beside(vines, Direction::North, MIDDLE)],
        STEP,
    );
    session.step(
        "finds the vines picked",
        &[operator.place_beside(vines, Direction::North, MIDDLE)],
        STEP,
    );
    session.step(
        "picks sweet berries",
        &[operator.place_beside(bush, Direction::North, MIDDLE)],
        STEP,
    );
    session.step(
        "finds the bush picked",
        &[operator.place_beside(bush, Direction::North, MIDDLE)],
        STEP,
    );
    run(
        session,
        &[
            "setblock 5 -60 5 sweet_berry_bush[age=2]",
            "item replace entity @s weapon.mainhand with bone_meal 2",
        ],
    );
    session.step(
        "feeds the bush bone meal",
        &[operator.place_beside(bush, Direction::North, MIDDLE)],
        STEP,
    );
    run(session, &["setblock 5 -60 5 sweet_berry_bush[age=3]"]);
    session.step(
        "picks the ripe bush holding bone meal",
        &[operator.place_beside(bush, Direction::North, MIDDLE)],
        STEP,
    );
}

fn pot_flowers(session: &mut Session, operator: &Sequence) {
    let pot = [2, -60, 6];
    run(
        session,
        &[
            "gamemode survival",
            "setblock 2 -60 6 flower_pot",
            "item replace entity @s weapon.mainhand with poppy 2",
        ],
    );
    session.step(
        "pots a poppy",
        &[operator.place_beside(pot, Direction::North, LOW)],
        STEP,
    );
    session.step(
        "can't pot another",
        &[operator.place_beside(pot, Direction::North, LOW)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with air"],
    );
    session.step(
        "takes the poppy back",
        &[operator.place_beside(pot, Direction::North, LOW)],
        STEP,
    );
    session.step(
        "finds the pot empty",
        &[operator.place_beside(pot, Direction::North, LOW)],
        STEP,
    );
}

fn ring_bells(session: &mut Session, operator: &Sequence) {
    let bell = [3, -60, 6];
    run(session, &["setblock 3 -60 6 bell[facing=north]"]);
    session.step(
        "rings the bell",
        &[operator.place_beside(bell, Direction::North, MIDDLE)],
        STEP,
    );
    session.step(
        "misses the bell's rim",
        &[operator.place_beside(bell, Direction::North, RIM)],
        STEP,
    );
    session.step(
        "hits the bell's side",
        &[operator.place_beside(bell, Direction::East, MIDDLE)],
        STEP,
    );
    session.step("hits the bell's top", &[operator.place_on_top(bell)], STEP);
}

fn eat_cakes(session: &mut Session, operator: &Sequence) {
    let cake = [4, -60, 7];
    let candle_cake = [5, -60, 7];
    let bare_cake = [3, -60, 7];
    run(
        session,
        &[
            "gamerule block_drops false",
            "setblock 4 -60 7 cake",
            "setblock 5 -60 7 candle_cake[lit=true]",
            "setblock 3 -60 7 cake[bites=6]",
        ],
    );
    session.step(
        "can't eat while full",
        &[operator.place_beside(cake, Direction::North, LOW)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with red_candle 2"],
    );
    session.step(
        "puts a candle on the cake",
        &[operator.place_on_top(cake)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with air"],
    );
    session.step(
        "snuffs the candle",
        &[operator.place_on_top(candle_cake)],
        STEP,
    );
    session.step(
        "snuffs nothing",
        &[operator.place_on_top(candle_cake)],
        STEP,
    );
    run(session, &["gamemode creative"]);
    session.step(
        "eats the candle cake",
        &[operator.place_beside(candle_cake, Direction::North, LOW)],
        STEP,
    );
    session.step(
        "eats a slice",
        &[operator.place_beside(candle_cake, Direction::North, LOW)],
        STEP,
    );
    session.step(
        "finishes a cake",
        &[operator.place_beside(bare_cake, Direction::North, LOW)],
        STEP,
    );
    run(session, &["setblock 6 -60 7 candle[lit=true,candles=3]"]);
    session.step(
        "snuffs candles",
        &[operator.place_on_top([6, -60, 7])],
        STEP,
    );
}
