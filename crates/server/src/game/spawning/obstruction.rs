use super::natural::spawn_box;
use super::placement::is_valid_empty_spawn_space;
use super::space::SpawnView;
use crate::game::entities::Entity;
use crate::game::entities::mob::{SpawnObstruction, spawn_obstruction};
use crate::physics::Aabb;

const GRASS_BLOCK: &str = "minecraft:grass_block";
const LEAVES: &str = "minecraft:leaves";
const GOLEM_CLEAR_ABOVE: i32 = 2;

pub trait Obstacles {
    type View: SpawnView;

    fn view(&self) -> &Self::View;

    fn unobstructed(&self, area: &Aabb) -> bool;

    fn no_collision_for(&self, _entity: &Entity, area: Aabb) -> bool {
        self.view().no_collision(area)
    }

    fn can_stand_on(&self, entity: &Entity, block: [i32; 3]) -> bool;
}

fn ocelot_ground(view: &impl SpawnView, [x, y, z]: [i32; 3]) -> bool {
    if y < view.sea_level() {
        return false;
    }
    let below = view.block([x, y - 1, z]);
    below.block().name() == GRASS_BLOCK || below.is_in_tag(LEAVES)
}

fn golem_room(obstacles: &impl Obstacles, golem: &Entity) -> bool {
    let view = obstacles.view();
    let [x, y, z] = golem.body.block_position();
    if !obstacles.can_stand_on(golem, [x, y - 1, z]) {
        return false;
    }
    for lift in 1..=GOLEM_CLEAR_ABOVE {
        let above = view.block([x, y + lift, z]);
        if !is_valid_empty_spawn_space(
            view,
            [x, y + lift, z],
            above,
            above.fluid().is_empty(),
            golem.kind,
        ) {
            return false;
        }
    }
    is_valid_empty_spawn_space(view, [x, y, z], view.block([x, y, z]), true, golem.kind)
        && obstacles.unobstructed(&golem.bounding_box())
}

pub fn check_spawn_obstruction(entity: &Entity, obstacles: &impl Obstacles) -> bool {
    let Some(obstruction) = spawn_obstruction(entity) else {
        return true;
    };
    let view = obstacles.view();
    let area = entity.bounding_box();
    match obstruction {
        SpawnObstruction::Entities => obstacles.unobstructed(&area),
        SpawnObstruction::Liquid => !view.contains_any_liquid(&area),
        SpawnObstruction::LiquidAndEntities => {
            !view.contains_any_liquid(&area) && obstacles.unobstructed(&area)
        }
        SpawnObstruction::Ocelot => {
            obstacles.unobstructed(&area)
                && !view.contains_any_liquid(&area)
                && ocelot_ground(view, entity.body.block_position())
        }
        SpawnObstruction::Warden => {
            !view.contains_any_liquid(&area)
                && obstacles.unobstructed(&area)
                && obstacles.no_collision_for(entity, spawn_box(entity.kind, entity.body.position))
        }
        SpawnObstruction::IronGolem => golem_room(obstacles, entity),
    }
}
