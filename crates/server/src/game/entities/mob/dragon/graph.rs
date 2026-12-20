use calcite_java::mth;
use calcite_pathfinding::{NodeGraph, Path};
use calcite_world::HeightmapKind;

use super::{Arena, Me};

const NODES: usize = 24;
const OUTER: usize = 12;
const MIDDLE: usize = 20;
const OUTER_RADIUS: f32 = 60.0;
const MIDDLE_RADIUS: f32 = 40.0;
const INNER_RADIUS: f32 = 20.0;
const BASE_LIFT: i32 = 5;
const MIDDLE_LIFT: i32 = 10;
const LOWEST: i32 = 73;
const ADJACENCY: [u32; NODES] = [
    6146, 8197, 8202, 16404, 32808, 32848, 65696, 131392, 131712, 263424, 526848, 525313, 1581057,
    3166214, 2138120, 6373424, 4358208, 12910976, 9044480, 9706496, 15216640, 13688832, 11763712,
    8257536,
];

fn ring(index: usize) -> (f32, f32, i32, i32) {
    let pi = std::f64::consts::PI;
    if index < OUTER {
        (OUTER_RADIUS, (pi / 12.0) as f32, index as i32, BASE_LIFT)
    } else if index < MIDDLE {
        (
            MIDDLE_RADIUS,
            (pi / 8.0) as f32,
            (index - OUTER) as i32,
            BASE_LIFT + MIDDLE_LIFT,
        )
    } else {
        (
            INNER_RADIUS,
            (pi / 4.0) as f32,
            (index - MIDDLE) as i32,
            BASE_LIFT,
        )
    }
}

fn build(arena: &Arena) -> NodeGraph {
    let positions: Vec<[i32; 3]> = (0..NODES)
        .map(|index| {
            let (radius, step, multiplier, lift) = ring(index);
            let angle = 2.0 * (-std::f64::consts::PI as f32 + step * multiplier as f32);
            let x = mth::floor(f64::from(radius * mth::cos(f64::from(angle))));
            let z = mth::floor(f64::from(radius * mth::sin(f64::from(angle))));
            let y = LOWEST.max(
                arena
                    .level
                    .height(HeightmapKind::MotionBlockingNoLeaves, x, z)
                    + lift,
            );
            [x, y, z]
        })
        .collect();
    NodeGraph::new(&positions, &ADJACENCY)
}

fn first_node(arena: &Arena) -> usize {
    match arena.fight {
        Some(fight) if fight.crystals > 0 => 0,
        _ => OUTER,
    }
}

pub fn closest_node(me: &mut Me, arena: &Arena) -> usize {
    if me.dragon.graph.is_none() {
        me.dragon.graph = Some(build(arena));
    }
    let position = me.position();
    closest_node_to(me, arena, position)
}

pub fn closest_node_to(me: &Me, arena: &Arena, [x, y, z]: [f64; 3]) -> usize {
    let first = first_node(arena);
    me.dragon.graph.as_ref().map_or(0, |graph| {
        graph.closest(first, [mth::floor(x), mth::floor(y), mth::floor(z)])
    })
}

pub fn find_path(
    me: &mut Me,
    arena: &Arena,
    start: usize,
    end: usize,
    last: Option<[i32; 3]>,
) -> Option<Path> {
    let first = first_node(arena);
    me.dragon.graph.as_mut()?.find_path(start, end, first, last)
}

pub fn wrap_target(arena: &Arena, index: i32, crystals_only: bool) -> usize {
    let alive = match arena.fight {
        Some(fight) => !crystals_only || fight.crystals > 0,
        None => false,
    };
    let wrapped = if alive {
        index.rem_euclid(OUTER as i32)
    } else {
        ((index - OUTER as i32) & 7) + OUTER as i32
    };
    wrapped as usize
}
