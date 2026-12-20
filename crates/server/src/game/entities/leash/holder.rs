use calcite_ai::PlayerGlimpse;

use super::super::Entities;
use super::super::controlling::controlling_player;
use super::super::entity::{Behavior, Entity};
use super::super::mob;
use crate::physics::Dimensions;

#[derive(Clone, Copy, Debug)]
pub struct Holder {
    pub position: [f64; 3],
    pub size: Dimensions,
    pub y_rot: f32,
    pub movement: [f64; 3],
    pub present: bool,
    pub quad: bool,
}

impl Holder {
    pub fn find(id: i32, store: &Entities, players: &[PlayerGlimpse]) -> Option<Holder> {
        if let Some(player) = players.iter().find(|player| player.glimpse.id == id) {
            return Some(Holder::of_player(player));
        }
        store
            .get(id)
            .map(|entity| Holder::of_entity(entity, players))
    }

    fn of_player(player: &PlayerGlimpse) -> Holder {
        let [width, height] = player.glimpse.size;
        Holder {
            position: player.glimpse.position,
            size: Dimensions {
                width,
                height,
                eye_height: 0.0,
            },
            y_rot: player.glimpse.rotation[0],
            movement: player.known_movement,
            present: player.glimpse.alive && !player.spectator,
            quad: false,
        }
    }

    fn of_entity(entity: &Entity, players: &[PlayerGlimpse]) -> Holder {
        let movement = if mob::state(entity).is_some_and(|_| mob::no_ai(&entity.data)) {
            [0.0; 3]
        } else {
            known_movement(entity, players)
        };
        Holder {
            position: entity.body.position,
            size: entity.size(),
            y_rot: entity.body.rotation[0],
            movement,
            present: alive(entity),
            quad: super::holds_quad(entity),
        }
    }

    pub fn center(&self) -> [f64; 3] {
        self.size.area(self.position).center()
    }
}

pub fn alive(entity: &Entity) -> bool {
    !entity.removed
        && (!matches!(entity.behavior, Behavior::Mob(_)) || mob::health(&entity.data) > 0.0)
}

pub fn known_movement(entity: &Entity, players: &[PlayerGlimpse]) -> [f64; 3] {
    let controller = controlling_player(entity, |id| {
        players
            .iter()
            .find(|player| player.glimpse.id == id)
            .map(|player| player.hands)
    });
    match controller.and_then(|id| players.iter().find(|player| player.glimpse.id == id)) {
        Some(player) if alive(entity) => player.known_movement,
        _ => entity.body.delta,
    }
}
