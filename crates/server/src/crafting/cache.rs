use std::sync::Mutex;

use calcite_items::ItemStack;

use super::{Grid, MapScales, find};

const CAPACITY: usize = 10;

struct Entry {
    key: Vec<Option<ItemStack>>,
    width: usize,
    height: usize,
    recipe: Option<u16>,
}

impl Entry {
    fn matches(&self, grid: &Grid) -> bool {
        self.width == grid.width
            && self.height == grid.height
            && self
                .key
                .iter()
                .zip(&grid.items)
                .all(|(key, item)| match (key, item) {
                    (None, None) => true,
                    (Some(key), Some(item)) => {
                        key.item == item.item && key.patch.same_entries(&item.patch)
                    }
                    _ => false,
                })
    }
}

static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

pub fn find_cached(grid: &Grid, maps: &mut dyn MapScales) -> Option<u16> {
    if grid.is_empty() {
        return None;
    }
    let mut entries = ENTRIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(index) = entries.iter().position(|entry| entry.matches(grid)) {
        let entry = entries.remove(index);
        let recipe = entry.recipe;
        entries.insert(0, entry);
        return recipe;
    }
    let recipe = find(grid, maps);
    let key = grid
        .items
        .iter()
        .map(|item| item.map(|stack| stack.copy_with_count(1)))
        .collect();
    entries.insert(
        0,
        Entry {
            key,
            width: grid.width,
            height: grid.height,
            recipe,
        },
    );
    entries.truncate(CAPACITY);
    recipe
}

pub fn clear_recipe_cache() {
    ENTRIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clear();
}
