use std::net::SocketAddr;

use calcite_protocol::play;

use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "startup-properties";
pub const PROPERTIES: &str = concat!(
    "network-compression-threshold=-1\n",
    "region-file-compression=lz4\n",
    "log-ips=false\n",
    "broadcast-console-to-ops=false\n",
    "hide-online-players=true\n",
    "force-gamemode=true\n",
    "gamemode=adventure\n",
    "simulation-distance=4\n",
    "max-chained-neighbor-updates=2\n",
    "op-permission-level=2\n",
    "function-permission-level=4\n",
    "enforce-secure-profile=false\n",
    "spawn-protection=3\n",
    "allow-flight=true\n",
);
pub const CONSOLE: &[&str] = &[
    "gamerule spawn_mobs false",
    "gamerule random_tick_speed 0",
    "forceload add 0 0",
    "say from the console",
];
const VISITOR: &str = "Visitor";
const OPERATOR_LINES: &[&str] = &[
    "stop",
    "op Visitor",
    "save-all",
    "tick rate 20",
    "seed",
    "list",
    "say hello",
    "data get entity @s playerGameType",
    "gamemode creative",
    "tp @s 8.5 -60 8.5 0 0",
    "setblock 10 -60 10 redstone_wire",
    "setblock 11 -60 10 redstone_wire",
    "setblock 12 -60 10 redstone_lamp",
    "setblock 9 -60 10 redstone_block",
    "execute if block 12 -60 10 redstone_lamp[lit=true]",
    "execute if block 11 -60 10 redstone_wire[power=14]",
    "setblock 9 -60 10 air",
    "execute if block 10 -60 10 redstone_wire[power=0]",
    "fill 10 -60 12 14 -60 12 sand",
    "fill 10 -61 12 14 -61 12 air",
    "execute if block 12 -61 12 sand",
];
const VISITOR_LINES: &[&str] = &["gamemode creative", "seed", "list", "me waves"];
const AFTER_RETURN: &[&str] = &[
    "data get entity Visitor playerGameType",
    "defaultgamemode survival",
    "data get entity Visitor playerGameType",
    "data get entity @s playerGameType",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, plot)
}

fn command(party: &mut Party, actor: &str, command: &str) {
    party.step(
        actor,
        &format!("/{command}"),
        &[play::chat_command(command)],
    );
}

fn plot(party: &mut Party) {
    party.join(OPERATOR);
    for line in OPERATOR_LINES {
        command(party, OPERATOR, line);
    }
    party.join(VISITOR);
    for line in VISITOR_LINES {
        command(party, VISITOR, line);
    }
    command(party, OPERATOR, "gamemode survival Visitor");
    party.leave(VISITOR);
    party.join(VISITOR);
    for line in AFTER_RETURN {
        command(party, OPERATOR, line);
    }
    party.leave(VISITOR);
    party.leave(OPERATOR);
}
