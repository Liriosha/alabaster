use calcite_data::Ingredient;

pub struct Stacked {
    amounts: Vec<(u32, i32)>,
}

fn accepts(ingredient: &[u32], item: u32) -> bool {
    ingredient.contains(&item)
}

impl Stacked {
    pub fn new() -> Stacked {
        Stacked {
            amounts: Vec::new(),
        }
    }

    pub fn account(&mut self, item: u32, count: i32) {
        self.add(item, count);
    }

    fn amount(&self, item: u32) -> i32 {
        self.amounts
            .iter()
            .find(|(known, _)| *known == item)
            .map_or(0, |(_, count)| *count)
    }

    fn add(&mut self, item: u32, count: i32) {
        match self.amounts.iter_mut().find(|(known, _)| *known == item) {
            Some((_, amount)) => *amount += count,
            None => self.amounts.push((item, count)),
        }
    }

    pub fn try_pick(
        &mut self,
        ingredients: &[Ingredient],
        capacity: i32,
        output: Option<&mut Vec<u32>>,
    ) -> bool {
        let mut picker = Picker::new(self, ingredients);
        picker.try_pick(self, capacity, output)
    }

    pub fn try_pick_all(
        &mut self,
        ingredients: &[Ingredient],
        max_size: i32,
        output: Option<&mut Vec<u32>>,
    ) -> i32 {
        let mut picker = Picker::new(self, ingredients);
        let mut min = 0;
        let mut max = max_size
            .min(self.result_upper_bound(ingredients))
            .saturating_add(1);
        loop {
            let mid = (min + max) / 2;
            if picker.try_pick(self, mid, None) {
                if max - min <= 1 {
                    if mid > 0 {
                        picker.try_pick(self, mid, output);
                    }
                    return mid;
                }
                min = mid;
            } else {
                max = mid;
            }
        }
    }

    fn result_upper_bound(&self, ingredients: &[Ingredient]) -> i32 {
        let mut min = i32::MAX;
        'ingredients: for ingredient in ingredients {
            let mut max = 0;
            for &(item, count) in &self.amounts {
                if count > max {
                    if accepts(ingredient, item) {
                        max = count;
                    }
                    if max >= min {
                        continue 'ingredients;
                    }
                }
            }
            min = max;
            if min == 0 {
                break;
            }
        }
        min
    }
}

struct Picker<'a> {
    ingredients: &'a [Ingredient],
    items: Vec<u32>,
    connected: Vec<bool>,
    assigned: Vec<bool>,
    satisfied: Vec<bool>,
    visited_ingredients: Vec<bool>,
    visited_items: Vec<bool>,
}

impl<'a> Picker<'a> {
    fn new(stacked: &Stacked, ingredients: &'a [Ingredient]) -> Picker<'a> {
        let items: Vec<u32> = stacked
            .amounts
            .iter()
            .filter(|&&(item, count)| {
                count > 0
                    && ingredients
                        .iter()
                        .any(|ingredient| accepts(ingredient, item))
            })
            .map(|&(item, _)| item)
            .collect();
        let pairs = items.len() * ingredients.len();
        let mut picker = Picker {
            ingredients,
            connected: vec![false; pairs],
            assigned: vec![false; pairs],
            satisfied: vec![false; ingredients.len()],
            visited_ingredients: vec![false; ingredients.len()],
            visited_items: vec![false; items.len()],
            items,
        };
        for (ingredient, accepted) in ingredients.iter().enumerate() {
            for item in 0..picker.items.len() {
                if accepts(accepted, picker.items[item]) {
                    let index = picker.pair(item, ingredient);
                    picker.connected[index] = true;
                }
            }
        }
        picker
    }

    fn pair(&self, item: usize, ingredient: usize) -> usize {
        item * self.ingredients.len() + ingredient
    }

    fn try_pick(
        &mut self,
        stacked: &mut Stacked,
        capacity: i32,
        output: Option<&mut Vec<u32>>,
    ) -> bool {
        if capacity <= 0 {
            return true;
        }
        let mut satisfied_count = 0;
        loop {
            let Some(path) = self.try_assigning_new_item(stacked, capacity) else {
                let valid = satisfied_count == self.ingredients.len();
                let mut output = output.filter(|_| valid);
                self.clear_visited();
                self.satisfied.fill(false);
                for ingredient in 0..self.ingredients.len() {
                    for item in 0..self.items.len() {
                        let index = self.pair(item, ingredient);
                        if self.assigned[index] {
                            self.assigned[index] = false;
                            stacked.add(self.items[item], capacity);
                            if let Some(output) = output.as_mut() {
                                output.push(self.items[item]);
                            }
                            break;
                        }
                    }
                }
                return valid;
            };
            stacked.add(self.items[path[0]], -capacity);
            self.satisfied[path[path.len() - 1]] = true;
            satisfied_count += 1;
            for step in 0..path.len() - 1 {
                if step % 2 == 0 {
                    let index = self.pair(path[step], path[step + 1]);
                    self.assigned[index] = true;
                } else {
                    let index = self.pair(path[step + 1], path[step]);
                    self.assigned[index] = false;
                }
            }
        }
    }

    fn clear_visited(&mut self) {
        self.visited_ingredients.fill(false);
        self.visited_items.fill(false);
    }

    fn try_assigning_new_item(&mut self, stacked: &Stacked, capacity: i32) -> Option<Vec<usize>> {
        self.clear_visited();
        for item in 0..self.items.len() {
            if stacked.amount(self.items[item]) >= capacity
                && let Some(path) = self.find_path(item)
            {
                return Some(path);
            }
        }
        None
    }

    fn find_path(&mut self, start: usize) -> Option<Vec<usize>> {
        let mut path = vec![start];
        self.visited_items[start] = true;
        while let Some(&last) = path.last() {
            let length = path.len();
            if (length - 1) % 2 == 0 {
                let next = (0..self.ingredients.len()).find(|&ingredient| {
                    let index = self.pair(last, ingredient);
                    !self.visited_ingredients[ingredient]
                        && self.connected[index]
                        && !self.assigned[index]
                });
                if let Some(ingredient) = next {
                    self.visited_ingredients[ingredient] = true;
                    path.push(ingredient);
                }
            } else {
                if !self.satisfied[last] {
                    return Some(path);
                }
                let next = (0..self.items.len()).find(|&item| {
                    !self.visited_items[item] && self.assigned[self.pair(item, last)]
                });
                if let Some(item) = next {
                    self.visited_items[item] = true;
                    path.push(item);
                }
            }
            if path.len() == length {
                path.pop();
            }
        }
        None
    }
}
