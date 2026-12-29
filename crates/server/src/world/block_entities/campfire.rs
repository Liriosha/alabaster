use calcite_nbt::{Compound, Tag};

use super::Container;

const SLOTS: usize = 4;
const COOKING_TIMES: &str = "CookingTimes";
const COOKING_TOTAL_TIMES: &str = "CookingTotalTimes";

#[derive(Clone, Debug, PartialEq)]
pub struct Campfire {
    pub food: Container,
    pub progress: [i32; SLOTS],
    pub total: [i32; SLOTS],
}

impl Default for Campfire {
    fn default() -> Campfire {
        Campfire {
            food: Container::new(SLOTS, true),
            progress: [0; SLOTS],
            total: [0; SLOTS],
        }
    }
}

fn times(tag: &Compound, key: &str, previous: [i32; SLOTS]) -> [i32; SLOTS] {
    let Some(Tag::IntArray(values)) = tag.get(key) else {
        return [0; SLOTS];
    };
    let mut times = previous;
    for (time, value) in times.iter_mut().zip(values) {
        *time = *value;
    }
    times
}

impl Campfire {
    pub fn load(&self, tag: &Compound) -> Campfire {
        let mut campfire = Campfire::default();
        campfire.food.load_items(tag);
        campfire.progress = times(tag, COOKING_TIMES, self.progress);
        campfire.total = times(tag, COOKING_TOTAL_TIMES, self.total);
        campfire
    }

    pub fn save(&self, tag: &mut Compound) {
        self.food.save(tag);
        tag.insert(
            COOKING_TIMES.to_owned(),
            Tag::IntArray(self.progress.to_vec()),
        );
        tag.insert(
            COOKING_TOTAL_TIMES.to_owned(),
            Tag::IntArray(self.total.to_vec()),
        );
    }

    pub fn update_tag(&self) -> Compound {
        let mut tag = Compound::new();
        self.food.save(&mut tag);
        tag
    }
}
