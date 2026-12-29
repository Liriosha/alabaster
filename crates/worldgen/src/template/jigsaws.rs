use calcite_data::{BlockState, Direction, identifier};
use calcite_nbt::Compound;

use crate::names::{NameId, empty, intern};
use crate::template::states::value;

#[derive(Clone, Copy, Debug)]
pub struct JigsawInfo {
    pub pos: [i32; 3],
    pub front: Direction,
    pub top: Direction,
    pub rollable: bool,
    pub name: NameId,
    pub pool: NameId,
    pub target: NameId,
    pub placement_priority: i32,
    pub selection_priority: i32,
}

fn orientation(state: BlockState) -> (Direction, Direction) {
    let text = value(state, "orientation").expect("a jigsaw has an orientation");
    let (front, top) = text
        .split_once('_')
        .expect("an orientation names its front and top");
    let direction = |name: &str| Direction::from_name(name).expect("orientations name directions");
    (direction(front), direction(top))
}

fn identifier_field(nbt: &Compound, key: &str) -> NameId {
    nbt.string(key)
        .and_then(|text| identifier::read(text).ok())
        .map_or_else(empty, |id| intern(&id))
}

fn rollable(nbt: &Compound, front: Direction) -> bool {
    match nbt.string("joint") {
        Some("rollable") => true,
        Some("aligned") => false,
        _ => matches!(front, Direction::Up | Direction::Down),
    }
}

impl JigsawInfo {
    pub fn parse(pos: [i32; 3], state: BlockState, nbt: &Compound) -> Option<JigsawInfo> {
        if state.block() != crate::block!("minecraft:jigsaw") {
            return None;
        }
        let (front, top) = orientation(state);
        Some(JigsawInfo {
            pos,
            front,
            top,
            rollable: rollable(nbt, front),
            name: identifier_field(nbt, "name"),
            pool: identifier_field(nbt, "pool"),
            target: identifier_field(nbt, "target"),
            placement_priority: nbt.int("placement_priority").unwrap_or(0),
            selection_priority: nbt.int("selection_priority").unwrap_or(0),
        })
    }
}
