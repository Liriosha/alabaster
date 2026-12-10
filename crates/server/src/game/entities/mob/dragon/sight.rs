use crate::game::play::body::Collider;
use calcite_ai::PlayerGlimpse;

use super::{Arena, Me};

const MIN_VISIBILITY_DISTANCE: f64 = 2.0;
const SIGHT_RANGE: f64 = 128.0;

#[derive(Clone, Copy)]
pub struct Combat {
    pub range: Option<f64>,
    pub line_of_sight: bool,
}

pub const ANYWHERE: Combat = Combat {
    range: None,
    line_of_sight: false,
};

pub fn line_of_sight(arena: &Arena, me: &Me, target: &PlayerGlimpse) -> bool {
    let from = me.eye();
    let to = [
        target.glimpse.position[0],
        target.glimpse.eye_y,
        target.glimpse.position[2],
    ];
    let distance = (0..3)
        .map(|axis| (to[axis] - from[axis]) * (to[axis] - from[axis]))
        .sum::<f64>()
        .sqrt();
    let context = Collider {
        living: true,
        ..Collider::default()
    }
    .context(me.body.fall_distance, me.body.position[1]);
    distance <= SIGHT_RANGE && arena.level.clip_colliders_for(from, to, &context).miss
}

fn sensed(me: &mut Me, arena: &Arena, target: &PlayerGlimpse) -> bool {
    let id = target.glimpse.id;
    if let Some(known) = me.sensing.cached(id) {
        return known;
    }
    let visible = line_of_sight(arena, me, target);
    me.sensing.remember(id, visible);
    visible
}

fn allied(me: &Me, arena: &Arena, target: &PlayerGlimpse) -> bool {
    let team = arena.teams.entity_team(me.uuid);
    team.is_some() && team == arena.teams.entity_team(target.uuid)
}

fn test(me: &mut Me, arena: &Arena, combat: Combat, target: &PlayerGlimpse) -> bool {
    if !target.seen_by_anyone || target.invulnerable || allied(me, arena, target) {
        return false;
    }
    if let Some(range) = combat.range {
        let distance = (range * target.visibility).max(MIN_VISIBILITY_DISTANCE);
        if me.distance_sqr(target.glimpse.position) > distance * distance {
            return false;
        }
    }
    !combat.line_of_sight || sensed(me, arena, target)
}

pub fn nearest_player(
    me: &mut Me,
    arena: &Arena,
    combat: Combat,
    origin: [f64; 3],
    selector: impl Fn(&PlayerGlimpse) -> bool,
) -> Option<PlayerGlimpse> {
    let mut best: Option<(f64, PlayerGlimpse)> = None;
    for player in arena.players {
        if !player.seen_by_anyone || !selector(player) || !test(me, arena, combat, player) {
            continue;
        }
        let distance = player.glimpse.distance_to_sqr(origin);
        if best.is_none_or(|(nearest, _)| distance < nearest) {
            best = Some((distance, *player));
        }
    }
    best.map(|(_, player)| player)
}
