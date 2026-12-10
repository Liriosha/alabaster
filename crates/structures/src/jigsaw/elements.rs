use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

use calcite_data::Direction;
use calcite_random::{LegacyRandom, RandomSource};
use calcite_worldgen::template::{JigsawInfo, random_palette, template};

use crate::definition::{ElementDef, NameId, PoolDef, PoolId, empty_pool};
use crate::geometry::{BoundingBox, Mirror, Rotation, offset, shuffle, template_box, transform};

pub use crate::definition::pool;

#[derive(Clone, Copy, Debug)]
pub struct Jigsaw {
    pub pos: [i32; 3],
    pub front: Direction,
    pub top: Direction,
    pub rollable: bool,
    pub name: Option<NameId>,
    pub pool: PoolId,
    pub target: NameId,
    pub placement_priority: i32,
    pub selection_priority: i32,
}

impl Jigsaw {
    fn placed(info: &JigsawInfo, position: [i32; 3], rotation: Rotation) -> Jigsaw {
        let [x, y, z] = transform(info.pos, Mirror::None, rotation, [0; 3]);
        Jigsaw {
            pos: [x + position[0], y + position[1], z + position[2]],
            front: rotation.rotate(info.front),
            top: rotation.rotate(info.top),
            rollable: info.rollable,
            name: Some(info.name),
            pool: info.pool,
            target: info.target,
            placement_priority: info.placement_priority,
            selection_priority: info.selection_priority,
        }
    }

    pub fn can_attach(&self, target: &Jigsaw) -> bool {
        self.front == target.front.opposite()
            && (self.rollable || self.top == target.top)
            && target.name.is_none_or(|name| name == self.target)
    }
}

pub fn ground_level_delta(_element: &ElementDef) -> i32 {
    1
}

pub fn has_bounding_box(element: &ElementDef) -> bool {
    match element {
        ElementDef::Empty => false,
        ElementDef::List { elements, .. } => {
            let mut boxed = elements
                .iter()
                .filter(|inner| !matches!(inner, ElementDef::Empty))
                .peekable();
            boxed.peek().is_some() && boxed.all(has_bounding_box)
        }
        _ => true,
    }
}

pub fn bounding_box(element: &ElementDef, position: [i32; 3], rotation: Rotation) -> BoundingBox {
    match element {
        ElementDef::Single { template: id, .. } => {
            template_box(position, rotation, [0; 3], Mirror::None, template(*id).size)
        }
        ElementDef::Feature { .. } => BoundingBox::at(position),
        ElementDef::List { elements, .. } => {
            let boxes: Vec<BoundingBox> = elements
                .iter()
                .filter(|inner| !matches!(inner, ElementDef::Empty))
                .map(|inner| bounding_box(inner, position, rotation))
                .collect();
            BoundingBox::encapsulating(&boxes)
                .expect("Unable to calculate boundingbox for ListPoolElement")
        }
        ElementDef::Empty => panic!("Invalid call to EmptyPoolElement.getBoundingBox, filter me!"),
    }
}

fn feature_jigsaw() -> Jigsaw {
    Jigsaw {
        pos: [0; 3],
        front: Direction::Down,
        top: Direction::South,
        rollable: true,
        name: None,
        pool: empty_pool(),
        target: empty_pool(),
        placement_priority: 0,
        selection_priority: 0,
    }
}

pub fn shuffled_order(
    element: &ElementDef,
    position: [i32; 3],
    rotation: Rotation,
    random: &mut LegacyRandom,
    order: &mut Vec<u16>,
) -> Vec<Jigsaw> {
    order.clear();
    match element {
        ElementDef::Single { template: id, .. } => {
            let data = template(*id);
            if data.palette_count() == 0 {
                return Vec::new();
            }
            let infos = data.jigsaws(random_palette(data.palette_count(), position));
            let jigsaws: Vec<Jigsaw> = infos
                .iter()
                .map(|info| Jigsaw::placed(info, [0; 3], rotation))
                .collect();
            order.extend(0..jigsaws.len() as u16);
            shuffle(order, random);
            if !infos
                .windows(2)
                .all(|pair| pair[0].selection_priority == pair[1].selection_priority)
            {
                order.sort_by_key(|&index| {
                    std::cmp::Reverse(jigsaws[usize::from(index)].selection_priority)
                });
            }
            jigsaws
        }
        ElementDef::Feature { .. } => {
            order.push(0);
            vec![feature_jigsaw()]
        }
        ElementDef::List { elements, .. } => {
            shuffled_order(&elements[0], position, rotation, random, order)
        }
        ElementDef::Empty => Vec::new(),
    }
}

pub fn shuffled_jigsaws(
    element: &ElementDef,
    position: [i32; 3],
    rotation: Rotation,
    random: &mut LegacyRandom,
) -> Vec<Jigsaw> {
    let mut order = Vec::new();
    let jigsaws = shuffled_order(element, position, rotation, random, &mut order);
    order
        .iter()
        .map(|&index| Jigsaw {
            pos: offset(jigsaws[usize::from(index)].pos, position),
            ..jigsaws[usize::from(index)]
        })
        .collect()
}

pub fn shuffled_templates(
    pool: &'static PoolDef,
    random: &mut LegacyRandom,
) -> Vec<&'static ElementDef> {
    let mut indices = pool.templates.to_vec();
    shuffle(&mut indices, random);
    indices
        .into_iter()
        .map(|index| &pool.elements[usize::from(index)])
        .collect()
}

pub fn random_template(pool: &'static PoolDef, random: &mut LegacyRandom) -> &'static ElementDef {
    if pool.templates.is_empty() {
        return &ElementDef::Empty;
    }
    let index = pool.templates[random.next_int_bounded(pool.templates.len() as i32) as usize];
    &pool.elements[usize::from(index)]
}

pub fn max_size(id: PoolId) -> i32 {
    static SIZES: LazyLock<RwLock<HashMap<PoolId, i32>>> = LazyLock::new(RwLock::default);
    if let Some(&size) = SIZES
        .read()
        .expect("no thread panics while it holds the pool sizes")
        .get(&id)
    {
        return size;
    }
    let size = pool(id).map_or(0, pool_max_size);
    SIZES
        .write()
        .expect("no thread panics while it holds the pool sizes")
        .insert(id, size);
    size
}

fn pool_max_size(pool: &PoolDef) -> i32 {
    pool.templates
        .iter()
        .map(|&index| &pool.elements[usize::from(index)])
        .filter(|element| !matches!(element, ElementDef::Empty))
        .map(|element| bounding_box(element, [0; 3], Rotation::None).y_span())
        .max()
        .unwrap_or(0)
}
