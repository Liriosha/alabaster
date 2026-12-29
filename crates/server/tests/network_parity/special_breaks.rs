use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{run, step_ticks_at_once};
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "special-breaks";
const PENDING: Duration = Duration::from_millis(2500);
const LOW: [i32; 3] = [-44, -60, 2];
const HIGH: [i32; 3] = [-44, -59, 2];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s -44 -60 0",
    "gamemode survival",
    "clear",
    "effect give @s haste infinite 255 true",
    "tick freeze",
];
const CLEAR: &[&str] = &["kill @e[type=!player]", "fill -46 -60 2 -42 -58 3 air"];
const LEFT: &[&str] = &[
    "execute if block -44 -60 2 air",
    "execute if block -44 -59 2 air",
];
const DONE: &[&str] = &["effect clear @s", "clear", "tick unfreeze"];
const RESAVE: &[&str] = &["setblock -44 -60 2 stone", "setblock -44 -60 2 air"];
const SHEARS: &str = "item replace entity @s weapon.mainhand with shears";
const EMPTY: &str = "item replace entity @s weapon.mainhand with air";
const SILK: &str =
    "item replace entity @s weapon.mainhand with netherite_pickaxe[enchantments={silk_touch:1}]";
const SURVIVAL: &str = "gamemode survival";
const CREATIVE: &str = "gamemode creative";
const TALL_GRASS: [&str; 2] = [
    "setblock -44 -60 2 tall_grass[half=lower]",
    "setblock -44 -59 2 tall_grass[half=upper]",
];
const SUNFLOWER: [&str; 2] = [
    "setblock -44 -60 2 sunflower[half=lower]",
    "setblock -44 -59 2 sunflower[half=upper]",
];
const PEONY: [&str; 2] = [
    "setblock -44 -60 2 peony[half=lower]",
    "setblock -44 -59 2 peony[half=upper]",
];
const PISTON: [&str; 3] = [
    "setblock -44 -60 3 redstone_block",
    "setblock -44 -60 2 piston[facing=up,extended=true]",
    "setblock -44 -59 2 piston_head[facing=up]",
];
const TRIPWIRE: [&str; 5] = [
    "setblock -46 -60 2 stone",
    "setblock -42 -60 2 stone",
    "setblock -45 -60 2 tripwire_hook[facing=east]",
    "setblock -43 -60 2 tripwire_hook[facing=west]",
    "setblock -44 -60 2 tripwire",
];
const ICE: &str = "setblock -44 -60 2 ice";
const ICE_OVER_WATER: [&str; 2] = ["setblock -44 -60 2 water", "setblock -44 -59 2 ice"];
const ICE_OVER_AIR: &str = "setblock -44 -59 2 ice";
const PUSH: [&str; 3] = [
    "setblock -44 -60 2 piston[facing=up]",
    "setblock -44 -59 2 stone",
    "setblock -44 -60 3 redstone_block",
];
const BLOWN: &[&str] = &[
    "setblock -44 -58 2 air destroy",
    "setblock -44 -59 2 air destroy",
];
const EGGS: &str = "setblock -44 -60 2 turtle_egg[eggs=3]";
const LAST_EGG: &str = "setblock -44 -60 2 turtle_egg[eggs=1]";

struct Break {
    scene: &'static [&'static str],
    label: &'static str,
    target: [i32; 3],
    strikes: usize,
}

const BREAKS: &[Break] = &[
    Break {
        scene: &[SHEARS, TALL_GRASS[0], TALL_GRASS[1]],
        label: "shears tall grass at its foot",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &[TALL_GRASS[0], TALL_GRASS[1]],
        label: "shears tall grass at its top",
        target: HIGH,
        strikes: 1,
    },
    Break {
        scene: &[EMPTY, SUNFLOWER[0], SUNFLOWER[1]],
        label: "picks a sunflower at its foot",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &[SUNFLOWER[0], SUNFLOWER[1]],
        label: "picks a sunflower at its top",
        target: HIGH,
        strikes: 1,
    },
    Break {
        scene: &[CREATIVE, PEONY[0], PEONY[1]],
        label: "erases a peony from its top",
        target: HIGH,
        strikes: 1,
    },
    Break {
        scene: &[PEONY[0], PEONY[1]],
        label: "erases a peony from its foot",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &[PISTON[0], PISTON[1], PISTON[2]],
        label: "erases a piston's head",
        target: HIGH,
        strikes: 1,
    },
    Break {
        scene: &[SURVIVAL, PISTON[0], PISTON[1], PISTON[2]],
        label: "breaks a piston's head",
        target: HIGH,
        strikes: 1,
    },
    Break {
        scene: &["setblock -44 -60 2 fire"],
        label: "puts out a fire",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &TRIPWIRE,
        label: "snaps a tripwire",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &[
            SHEARS,
            TRIPWIRE[0],
            TRIPWIRE[1],
            TRIPWIRE[2],
            TRIPWIRE[3],
            TRIPWIRE[4],
        ],
        label: "cuts a tripwire",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &[EMPTY, ICE],
        label: "breaks ice on the ground",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &ICE_OVER_WATER,
        label: "breaks ice over water",
        target: HIGH,
        strikes: 1,
    },
    Break {
        scene: &[ICE_OVER_AIR],
        label: "breaks ice over air",
        target: HIGH,
        strikes: 1,
    },
    Break {
        scene: &[SILK, ICE],
        label: "takes ice with Silk Touch",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &[EMPTY, EGGS],
        label: "breaks one of three turtle eggs",
        target: LOW,
        strikes: 2,
    },
    Break {
        scene: &[LAST_EGG],
        label: "breaks the last turtle egg",
        target: LOW,
        strikes: 1,
    },
    Break {
        scene: &[SILK, EGGS],
        label: "takes a turtle egg with Silk Touch",
        target: LOW,
        strikes: 2,
    },
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, breaks)])
}

fn breaks(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let hand = Sequence::default();
    run(session, SETUP);
    for broken in BREAKS {
        run(session, broken.scene);
        for _ in 0..broken.strikes {
            session.answered(broken.label, &[hand.start(broken.target)]);
        }
        run(session, LEFT);
        run(session, CLEAR);
    }
    run(session, &[CREATIVE]);
    run(session, &PUSH);
    step_ticks_at_once(session, 1);
    session.answered("erases a moving piston head", &[hand.start(HIGH)]);
    run(session, LEFT);
    run(session, CLEAR);
    run(session, &PUSH);
    step_ticks_at_once(session, 1);
    run(session, BLOWN);
    run(session, LEFT);
    run(session, CLEAR);
    run(session, DONE);
    session.step(
        "lets the scheduled ticks run",
        &[play::client_tick_end()],
        PENDING,
    );
    run(session, RESAVE);
}
