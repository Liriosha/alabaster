use calcite_ai::Glimpse;
use calcite_ai::brain::sensors::ItemSeer;
use calcite_ai::brain::{BrainView, PositionTracker};

use super::world::World;

const ITEM_SIZE: f32 = 0.25;
const ITEM_EYE: f32 = 0.2125;
const MOB_SIZE: f32 = 0.9;

pub struct Item {
    pub id: i32,
    pub position: [f64; 3],
}

impl Item {
    pub fn glimpse(&self) -> Glimpse {
        Glimpse {
            id: self.id,
            position: self.position,
            eye_y: self.position[1] + f64::from(ITEM_EYE),
            rotation: [0.0; 2],
            alive: true,
            size: [ITEM_SIZE, ITEM_SIZE],
        }
    }

    fn area(&self) -> ([f64; 3], [f64; 3]) {
        let [x, y, z] = self.position;
        let half = f64::from(ITEM_SIZE / 2.0);
        (
            [x - half, y, z - half],
            [x + half, y + f64::from(ITEM_SIZE), z + half],
        )
    }
}

#[derive(Clone, Copy, Default)]
pub enum GiveTarget {
    #[default]
    None,
    Player(i32),
    Block([i32; 3]),
}

#[derive(Default)]
pub struct Loot {
    pub items: Vec<Item>,
    pub can_pick_up: bool,
    pub wanting: bool,
    pub carrying: bool,
    pub give: GiveTarget,
}

impl Loot {
    pub fn glimpse(&self, id: i32) -> Option<Glimpse> {
        self.items
            .iter()
            .find(|item| item.id == id)
            .map(Item::glimpse)
    }
}

pub fn give_target(world: &mut World) -> Option<PositionTracker> {
    match world.hunt.loot.give {
        GiveTarget::None => None,
        GiveTarget::Player(id) => Some(PositionTracker::Entity {
            id,
            track_eye_height: true,
            target_eye_height: false,
        }),
        GiveTarget::Block(block) => Some(PositionTracker::Block(block)),
    }
}

pub fn wanting(world: &World) -> bool {
    world.hunt.loot.wanting
}

pub fn carrying(world: &World) -> bool {
    world.hunt.loot.carrying
}

pub fn not_seeing_wanted(world: &World) -> bool {
    !world
        .memories()
        .has(calcite_ai::brain::MemoryKind::NearestVisibleWantedItem)
}

pub fn throw(world: &mut World, [x, y, z]: [f64; 3]) {
    world.events.push(format!(
        "throw {} {} {}",
        x.to_bits() as i64,
        y.to_bits() as i64,
        z.to_bits() as i64
    ));
}

impl ItemSeer for World {
    fn items_near(&self, [dx, dy, dz]: [f64; 3]) -> Vec<Glimpse> {
        let [x, y, z] = self.body.position;
        let half = f64::from(MOB_SIZE / 2.0);
        let height = f64::from(MOB_SIZE);
        let (min, max) = (
            [x - half - dx, y - dy, z - half - dz],
            [x + half + dx, y + height + dy, z + half + dz],
        );
        self.hunt
            .loot
            .items
            .iter()
            .filter(|item| {
                let (low, high) = item.area();
                (0..3).all(|axis| low[axis] < max[axis] && high[axis] > min[axis])
            })
            .map(Item::glimpse)
            .collect()
    }

    fn wants_to_pick_up(&self, _item: i32) -> bool {
        true
    }

    fn can_pick_up_loot(&self) -> bool {
        self.hunt.loot.can_pick_up
    }

    fn within_border(&self, _block: [i32; 3]) -> bool {
        true
    }
}
