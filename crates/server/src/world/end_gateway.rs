use std::sync::LazyLock;

use calcite_data::Block;
use calcite_worldgen::feature::LevelReader;

use super::Level;
use super::block_entities::{Data, Gateway};
use super::blocks::{Pos, named};

const COOLDOWN_TIME: i32 = 40;
const ATTENTION_INTERVAL: i64 = 2400;
const COOLDOWN_EVENT: u8 = 1;
const EXIT_SEARCH_RISE: i32 = 2;
const EXIT_SEARCH_REACH: i32 = 5;

static GATEWAY: LazyLock<Block> = LazyLock::new(|| named("minecraft:end_gateway"));
static BEDROCK: LazyLock<Block> = LazyLock::new(|| named("minecraft:bedrock"));

impl Level {
    fn gateway(&self, pos: Pos) -> Option<&Gateway> {
        match &self.block_entity(pos)?.data {
            Data::Gateway(gateway) => Some(gateway),
            _ => None,
        }
    }

    fn gateway_mut(&mut self, pos: Pos) -> Option<&mut Gateway> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::Gateway(gateway) => Some(gateway),
            _ => None,
        }
    }

    pub(super) fn gateway_exit(&self, pos: Pos) -> Option<Pos> {
        self.gateway(pos)?.exit
    }

    pub(super) fn gateway_exact(&self, pos: Pos) -> bool {
        self.gateway(pos).is_some_and(|gateway| gateway.exact)
    }

    pub(super) fn set_gateway_exit(&mut self, pos: Pos, exit: Pos, exact: bool) {
        let Some(gateway) = self.gateway_mut(pos) else {
            return;
        };
        gateway.exit = Some(exit);
        gateway.exact = exact;
        self.block_entity_changed(pos);
    }

    pub fn gateway_open(&self, pos: Pos) -> bool {
        self.gateway(pos)
            .is_some_and(|gateway| !gateway.is_cooling_down())
    }

    pub(in crate::world) fn tick_gateway(&mut self, pos: Pos) {
        let Some(gateway) = self.gateway_mut(pos) else {
            return;
        };
        let (spawning, cooling) = (gateway.is_spawning(), gateway.is_cooling_down());
        gateway.age += 1;
        if cooling {
            gateway.cooldown -= 1;
        } else if gateway.age % ATTENTION_INTERVAL == 0 {
            self.trigger_gateway_cooldown(pos, pos);
        }
        if self.gateway(pos).is_some_and(|gateway| {
            spawning != gateway.is_spawning() || cooling != gateway.is_cooling_down()
        }) {
            self.block_entity_changed(pos);
        }
    }

    pub fn trigger_gateway_cooldown(&mut self, pos: Pos, event_at: Pos) {
        let Some(gateway) = self.gateway_mut(pos) else {
            return;
        };
        gateway.cooldown = COOLDOWN_TIME;
        self.block_event(event_at, *GATEWAY, COOLDOWN_EVENT, 0);
        self.block_entity_changed(pos);
    }

    pub(in crate::world) fn gateway_triggered(&mut self, pos: Pos, b0: u8) -> bool {
        if b0 != COOLDOWN_EVENT {
            return false;
        }
        if let Some(gateway) = self.gateway_mut(pos) {
            gateway.cooldown = COOLDOWN_TIME;
        }
        true
    }

    pub fn gateway_destination(&self, pos: Pos) -> Option<[f64; 3]> {
        let gateway = self.gateway(pos)?;
        let exit = gateway.exit?;
        let [x, y, z] = if gateway.exact {
            exit
        } else {
            self.exit_above_tallest(exit)
        };
        Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5])
    }

    fn exit_above_tallest(&self, exit: Pos) -> Pos {
        let [x, y, z] = self.tallest_block(
            [exit[0], exit[1] + EXIT_SEARCH_RISE, exit[2]],
            EXIT_SEARCH_REACH,
            false,
        );
        [x, y + 1, z]
    }

    pub(super) fn tallest_block(&self, around: Pos, reach: i32, allow_bedrock: bool) -> Pos {
        let (min_y, max_y) = (
            self.dimension_type.min_y,
            self.dimension_type.min_y + self.dimension_type.height - 1,
        );
        let mut tallest: Option<Pos> = None;
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                if dx == 0 && dz == 0 && !allow_bedrock {
                    continue;
                }
                let floor = tallest.map_or(min_y, |tallest| tallest[1]);
                for y in (floor + 1..=max_y).rev() {
                    let pos = [around[0] + dx, y, around[2] + dz];
                    let state = self.block(pos);
                    if self.collision_shape_full_block(state, pos)
                        && (allow_bedrock || state.block() != *BEDROCK)
                    {
                        tallest = Some(pos);
                        break;
                    }
                }
            }
        }
        tallest.unwrap_or(around)
    }
}
