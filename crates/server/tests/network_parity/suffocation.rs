use super::datapacks::run_reloading;
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const WALLS: &[&str] = &[
    "gamemode survival",
    "forceload add 0 0",
    "summon pig 4.5 -60 4.5 {NoAI:1b,Tags:[\"walled\"],UUID:[I;9,10,11,12]}",
    "function walls:stone",
    "function walls:glass",
    "function walls:dirt",
    "data get entity @e[tag=walled,limit=1] Health",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "suffocation from tags",
        &[(OPERATOR, walls)],
    )
}

fn walls(session: &mut Session) {
    run_reloading(session, WALLS);
}
