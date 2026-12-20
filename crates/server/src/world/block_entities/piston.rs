use calcite_data::{Block, BlockState, Direction, identifier};
use calcite_nbt::{Compound, Tag};
use calcite_world::block_state;

use super::bool_or;

#[derive(Clone, Debug, PartialEq)]
pub struct MovingPiston {
    pub moved: BlockState,
    pub direction: Direction,
    pub progress: f32,
    pub progress_o: f32,
    pub extending: bool,
    pub source: bool,
    pub last_ticked: i64,
}

impl Default for MovingPiston {
    fn default() -> MovingPiston {
        MovingPiston {
            moved: BlockState::AIR,
            direction: Direction::Down,
            progress: 0.0,
            progress_o: 0.0,
            extending: false,
            source: false,
            last_ticked: 0,
        }
    }
}

impl MovingPiston {
    pub fn movement(&self) -> Direction {
        if self.extending {
            self.direction
        } else {
            self.direction.opposite()
        }
    }

    pub fn load(&self, tag: &Compound) -> MovingPiston {
        let progress = tag
            .get("progress")
            .and_then(Tag::float_value)
            .unwrap_or(0.0);
        MovingPiston {
            moved: tag
                .get("blockState")
                .and_then(read_state)
                .unwrap_or(BlockState::AIR),
            direction: tag
                .get("facing")
                .and_then(Tag::byte_value)
                .map(|id| {
                    Direction::ALL
                        [(i32::from(id) % Direction::ALL.len() as i32).unsigned_abs() as usize]
                })
                .unwrap_or(Direction::Down),
            progress,
            progress_o: progress,
            extending: bool_or(tag, "extending", false),
            source: bool_or(tag, "source", false),
            last_ticked: self.last_ticked,
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert("blockState".to_owned(), block_state(self.moved));
        tag.insert("facing".to_owned(), Tag::Byte(self.direction as i8));
        tag.insert("progress".to_owned(), Tag::Float(self.progress_o));
        tag.insert("extending".to_owned(), Tag::Byte(i8::from(self.extending)));
        tag.insert("source".to_owned(), Tag::Byte(i8::from(self.source)));
    }
}

fn read_state(tag: &Tag) -> Option<BlockState> {
    match tag {
        Tag::String(name) => Some(Block::from_name(&identifier::parse(name)?)?.default_state()),
        Tag::Compound(state) => {
            let Some(Tag::String(id)) = state.get("id") else {
                return None;
            };
            let mut result = Block::from_name(&identifier::parse(id)?)?.default_state();
            if let Some(Tag::Compound(properties)) = state.get("properties") {
                for (property, value) in properties.iter() {
                    if let Tag::String(value) = value
                        && let Some(changed) = result.with_named(property, value)
                    {
                        result = changed;
                    }
                }
            }
            Some(result)
        }
        _ => None,
    }
}
