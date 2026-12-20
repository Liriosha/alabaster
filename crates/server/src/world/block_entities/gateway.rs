use calcite_nbt::{Compound, Tag};

use super::{Pos, bool_or};

const AGE: &str = "Age";
const EXIT: &str = "exit_portal";
const EXACT: &str = "ExactTeleport";
const SPAWN_TIME: i64 = 200;
const MAX_HEIGHT: i32 = 20_000_000;
const MAX_HORIZONTAL: i32 = 30_000_000;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Gateway {
    pub age: i64,
    pub cooldown: i32,
    pub exit: Option<Pos>,
    pub exact: bool,
}

fn in_spawnable_bounds([x, y, z]: Pos) -> bool {
    (-MAX_HEIGHT..MAX_HEIGHT).contains(&y)
        && (-MAX_HORIZONTAL..MAX_HORIZONTAL).contains(&x)
        && (-MAX_HORIZONTAL..MAX_HORIZONTAL).contains(&z)
}

impl Gateway {
    pub fn load(&self, tag: &Compound) -> Gateway {
        let exit = match tag.get(EXIT) {
            Some(Tag::IntArray(values)) => <[i32; 3]>::try_from(values.as_slice())
                .ok()
                .filter(|exit| in_spawnable_bounds(*exit)),
            _ => None,
        };
        Gateway {
            age: tag.get(AGE).and_then(Tag::long_value).unwrap_or(0),
            cooldown: self.cooldown,
            exit,
            exact: bool_or(tag, EXACT, false),
        }
    }

    pub fn save(&self, tag: &mut Compound) {
        tag.insert(AGE.to_owned(), Tag::Long(self.age));
        if let Some(exit) = self.exit {
            tag.insert(EXIT.to_owned(), Tag::IntArray(exit.to_vec()));
        }
        if self.exact {
            tag.insert(EXACT.to_owned(), Tag::Byte(1));
        }
    }

    pub fn is_spawning(&self) -> bool {
        self.age < SPAWN_TIME
    }

    pub fn is_cooling_down(&self) -> bool {
        self.cooldown > 0
    }
}
