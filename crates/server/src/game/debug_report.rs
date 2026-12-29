use calcite_data::game_rules;

use super::Game;
use super::commands::GAME_MODES;

const GAME_RULES_FILE: &str = "server/gamerules.txt";
const PROPERTIES_FILE: &str = "server/server.properties.txt";
const NAMESPACE: &str = "minecraft:";

impl Game {
    pub(super) fn debug_report(&self) -> Vec<(String, String)> {
        vec![
            (GAME_RULES_FILE.to_owned(), self.game_rules_dump()),
            (PROPERTIES_FILE.to_owned(), self.properties_dump()),
        ]
    }

    fn game_rules_dump(&self) -> String {
        let rules = &self.shared.world.rules;
        game_rules()
            .iter()
            .enumerate()
            .filter_map(|(id, rule)| {
                Some(format!(
                    "{NAMESPACE}{}={}\n",
                    rule.name,
                    rules.get(id)?.serialize()
                ))
            })
            .collect()
    }

    fn properties_dump(&self) -> String {
        let properties = &self.shared.properties;
        let game_mode = GAME_MODES[usize::from(properties.game_mode)].to_uppercase();
        [
            format!("sync-chunk-writes={}", properties.sync_chunk_writes),
            format!("gamemode={game_mode}"),
            format!(
                "entity-broadcast-range-percentage={}",
                properties.entity_broadcast_range_percentage
            ),
            format!("max-world-size={}", properties.max_world_size),
            format!("view-distance={}", properties.view_distance),
            format!("simulation-distance={}", properties.simulation_distance),
            format!("generate-structures={}", properties.generate_structures),
            format!("use-native={}", properties.use_native_transport),
            format!("rate-limit={}", properties.rate_limit),
            format!(
                "command-spam-threshold-seconds={}",
                properties.command_spam_threshold_seconds
            ),
            format!(
                "chat-spam-threshold-seconds={}",
                properties.chat_spam_threshold_seconds
            ),
        ]
        .iter()
        .map(|line| format!("{line}\n"))
        .collect()
    }
}
