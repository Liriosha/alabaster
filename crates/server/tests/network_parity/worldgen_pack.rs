use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use calcite_protocol::play;

use super::datapacks::add_later;
use super::pair::Pair;
use super::party::{Party, drive_parties};
use super::players::OPERATOR;
use super::sight::short_view;

pub const GROUP: &str = "worldgen-pack";
pub const VIEW_DISTANCE: u8 = 3;
const GENERATION: Duration = Duration::from_secs(20);
const WILDS: &str = "execute in custom:wilds run tp @s 0.5 200 0.5";
const BOARD: &str = "execute in custom:board run tp @s 0.5 200 0.5";
const SHEET: &str = "execute in custom:sheet run tp @s 0.5 200 0.5";
const HIDDEN: &str = "execute in custom:hidden run forceload add 0 0";
const THINNED: &str = "thinned";
const THIN: &str = "datapack enable \"file/thinned\"";
const LIST: &str = "datapack list";
const RELOADED: &str = "update_tags ";
const HIDDEN_AFTER_RELOAD: &str = "execute in custom:hidden run forceload add 1600 1600";

pub fn drive(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    drive_parties((vanilla, None), (ours, None), GROUP, explore)
}

pub fn drive_reloaded(pair: &Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let servers: [&Path; 2] = [pair.vanilla.dir.as_path(), pair.ours.dir.as_path()];
    add_later(GROUP, THINNED, servers);
    drive_parties((vanilla, None), (ours, None), GROUP, thin)
}

fn thin(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step_awaiting(
        OPERATOR,
        "lists the packs, which finds the new one",
        &[play::chat_command(LIST)],
        answered,
    );
    party.step_awaiting(
        OPERATOR,
        "enables a pack that empties the steppe's ore tag",
        &[play::chat_command(THIN)],
        reloaded,
    );
    party.step_while_generating(
        OPERATOR,
        "force-loads a steppe chunk made after the reload",
        &[play::chat_command(HIDDEN_AFTER_RELOAD)],
        GENERATION,
    );
    party.leave(OPERATOR);
}

fn answered(_: &str) -> bool {
    true
}

fn reloaded(entry: &str) -> bool {
    entry.starts_with(RELOADED)
}

fn explore(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    party.confirm_teleports(OPERATOR);
    party.step(
        OPERATOR,
        "flies",
        &[play::chat_command("gamemode spectator")],
    );
    party.step_while_generating(
        OPERATOR,
        "enters the wilds",
        &[play::chat_command(WILDS)],
        GENERATION,
    );
    party.step_while_generating(
        OPERATOR,
        "crosses to the board",
        &[play::chat_command(BOARD)],
        GENERATION,
    );
    party.step_while_generating(
        OPERATOR,
        "crosses to the sheet",
        &[play::chat_command(SHEET)],
        GENERATION,
    );
    party.step_while_generating(
        OPERATOR,
        "force-loads a chunk where no player can go",
        &[play::chat_command(HIDDEN)],
        GENERATION,
    );
    party.leave(OPERATOR);
}
