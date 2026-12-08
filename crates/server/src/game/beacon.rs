use crate::physics::Aabb;
use crate::world::beacon::BeaconEvent;

use super::Game;
use super::play::EffectInstance;

const RANGE_PER_LEVEL: i32 = 10;
const BASE_RANGE: i32 = 10;
const SECONDS_PER_LEVEL: i32 = 2;
const BASE_SECONDS: i32 = 9;
const TICKS_PER_SECOND: i32 = 20;
const FULL_LEVELS: i32 = 4;
const CONSTRUCT_REACH: [f64; 3] = [10.0, 5.0, 10.0];
const CONSTRUCT_DEPTH: f64 = 4.0;

impl Game {
    pub(super) fn beacon_event(&mut self, level: usize, event: BeaconEvent) {
        match event {
            BeaconEvent::Powers {
                pos,
                levels,
                primary,
                secondary,
            } => self.apply_beacon_powers(level, pos, levels, primary, secondary),
            BeaconEvent::Constructed {
                pos: [x, y, z],
                levels,
            } => {
                let corner = [f64::from(x), f64::from(y), f64::from(z)];
                let area = Aabb::new(corner, [corner[0], corner[1] - CONSTRUCT_DEPTH, corner[2]])
                    .inflate(CONSTRUCT_REACH);
                for id in self.players_touching(level, &area) {
                    let mut others = Vec::new();
                    self.with_arena(id, &mut others, |player, arena| {
                        player.trigger_construct_beacon(levels, arena)
                    });
                    self.broadcast_from(id, &others);
                    self.flush_signals(id);
                }
            }
        }
    }

    fn apply_beacon_powers(
        &mut self,
        level: usize,
        pos: [i32; 3],
        levels: i32,
        primary: usize,
        secondary: Option<usize>,
    ) {
        let range = f64::from(levels * RANGE_PER_LEVEL + BASE_RANGE);
        let amplifier = i32::from(levels >= FULL_LEVELS && Some(primary) == secondary);
        let duration = (BASE_SECONDS + levels * SECONDS_PER_LEVEL) * TICKS_PER_SECOND;
        let height = f64::from(self.shared.world.levels[level].dimension_type.height);
        let area = Aabb::of_block(pos)
            .inflate([range; 3])
            .expand_towards([0.0, height, 0.0]);
        let players = self.players_touching(level, &area);
        let mut effects = vec![(primary, amplifier)];
        if let Some(secondary) =
            secondary.filter(|&secondary| levels >= FULL_LEVELS && secondary != primary)
        {
            effects.push((secondary, 0));
        }
        for (effect, amplifier) in effects {
            for &id in &players {
                let mut others = Vec::new();
                self.with_arena(id, &mut others, |player, arena| {
                    player.add_effect(
                        EffectInstance::new(effect, duration, amplifier, true, true),
                        arena,
                    )
                });
                self.broadcast_from(id, &others);
                self.flush_signals(id);
            }
        }
    }

    pub(super) fn players_touching(
        &self,
        level: usize,
        area: &Aabb,
    ) -> Vec<crate::messages::ConnectionId> {
        self.in_game()
            .filter(|(_, player)| player.level_index() == level && !player.is_spectator())
            .filter(|(_, player)| player.bounding_box(&self.shared).intersects(area))
            .map(|(id, _)| id)
            .collect()
    }
}
