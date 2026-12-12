use super::interaction::{MAIN_HAND, SETUP, SPAWN_AWAY, Sequence, select, set_up};
use super::join::Session;
use super::pair::Pair;
use super::party::{Party, compare_parties};
use super::placing::ground;
use super::scenario::compare_scenarios;
use super::waits::STEP;

pub const VISITOR: &str = "Visitor";
pub const RANGER: &str = "Ranger";
pub const HELPER: &str = "Helper";

const AWAY: &[&str] = &[
    SPAWN_AWAY,
    "worldborder center -49.5 -49.5",
    "worldborder set 105",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    set_up(pair, &SETUP[..1]);
    let (vanilla, ours) = pair.addresses();
    let mut failures =
        compare_scenarios((vanilla, None), (ours, None), "reach", &[(VISITOR, visit)]);
    set_up(pair, AWAY);
    failures.extend(compare_parties(
        (vanilla, None),
        (ours, None),
        "reach",
        range,
    ));
    failures
}

fn visit(session: &mut Session) {
    let visitor = Sequence::default();
    session.step(
        "places near spawn",
        &[visitor.place_on_top([3, -61, 3])],
        STEP,
    );
    session.step("digs near spawn", &[visitor.start([3, -61, 3])], STEP);
    session.step(
        "reaches too far",
        &[visitor.start([10, -61, 10]), visitor.abort([10, -61, 10])],
        STEP,
    );
    session.step(
        "uses stone in the air",
        &[visitor.use_item(MAIN_HAND, [-45.0, 5.0])],
        STEP,
    );
}

fn range(party: &mut Party<'_>) {
    let ranger = Sequence::default();
    let helper = Sequence::default();
    party.join(RANGER);
    party.join(HELPER);
    party.step(
        HELPER,
        "places packed ice",
        &[helper.place_on_top(ground(0, -1))],
    );
    party.step(HELPER, "takes stone", &[select(1)]);
    party.step(
        HELPER,
        "places stone",
        &[helper.place_on_top(ground(0, -2))],
    );
    party.step(RANGER, "breaks what it may", &[ranger.start([0, -60, -1])]);
    party.step(RANGER, "cannot break stone", &[ranger.start([0, -60, -2])]);
    party.step(RANGER, "takes the placeable stone", &[select(1)]);
    party.step(
        RANGER,
        "places on grass",
        &[ranger.place_on_top(ground(-1, 0))],
    );
    party.step(
        RANGER,
        "cannot place on stone",
        &[ranger.place_on_top([-1, -60, 0])],
    );
    party.step(RANGER, "takes plain stone", &[select(2)]);
    party.step(
        RANGER,
        "cannot place it",
        &[ranger.place_on_top(ground(-1, 1))],
    );
    party.step(RANGER, "takes the placeable stone again", &[select(1)]);
    party.step(
        RANGER,
        "places past the border",
        &[ranger.place_on_top(ground(3, 0))],
    );
    party.step(RANGER, "digs past the border", &[ranger.start([3, -61, 0])]);
    party.leave(RANGER);
}
