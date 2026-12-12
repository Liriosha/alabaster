use calcite_nbt::{Compound, Tag};

const BLOCK_LIGHT_LIMIT: &str = "block_light_limit";
const SKY_LIGHT_LIMIT: &str = "sky_light_limit";
const MIN_INCLUSIVE: &str = "min_inclusive";
const MAX_INCLUSIVE: &str = "max_inclusive";
const LIGHT_RANGE: [i32; 2] = [0, 15];

pub struct LightLimits {
    pub block: [i32; 2],
    pub sky: [i32; 2],
}

fn bounds(min: Option<i32>, max: Option<i32>) -> Option<[i32; 2]> {
    Some([min?, max?])
}

fn read_limit(rules: &Compound, key: &str) -> [i32; 2] {
    let range = match rules.get(key) {
        Some(Tag::List(values)) if values.len() == 2 => {
            bounds(values[0].int_value(), values[1].int_value())
        }
        Some(Tag::IntArray(values)) if values.len() == 2 => Some([values[0], values[1]]),
        Some(Tag::Compound(range)) => bounds(
            range.get(MIN_INCLUSIVE).and_then(Tag::int_value),
            range.get(MAX_INCLUSIVE).and_then(Tag::int_value),
        ),
        Some(value) => value.int_value().map(|limit| [limit, limit]),
        None => None,
    };
    range.filter(|[min, max]| min <= max).unwrap_or(LIGHT_RANGE)
}

fn write_limit(rules: &mut Compound, key: &str, [min, max]: [i32; 2]) {
    if [min, max] == LIGHT_RANGE {
        return;
    }
    let value = if min == max {
        Tag::Int(min)
    } else {
        Tag::List(vec![Tag::Int(min), Tag::Int(max)])
    };
    rules.insert(key.to_owned(), value);
}

impl LightLimits {
    pub fn decode(tag: &Tag) -> (Option<LightLimits>, Vec<String>) {
        let Tag::Compound(rules) = tag else {
            return (None, vec![format!("Not a map: {tag}")]);
        };
        let limits = LightLimits::read(rules);
        let [low, high] = LIGHT_RANGE;
        let errors: Vec<String> = [limits.block, limits.sky]
            .iter()
            .filter(|[min, max]| *min < low || *max > high)
            .map(|_| format!("Light values must be withing range [{low}, {high}]"))
            .collect();
        (errors.is_empty().then_some(limits), errors)
    }

    pub fn read(rules: &Compound) -> LightLimits {
        LightLimits {
            block: read_limit(rules, BLOCK_LIGHT_LIMIT),
            sky: read_limit(rules, SKY_LIGHT_LIMIT),
        }
    }

    pub fn write(&self) -> Compound {
        let mut rules = Compound::new();
        write_limit(&mut rules, BLOCK_LIGHT_LIMIT, self.block);
        write_limit(&mut rules, SKY_LIGHT_LIMIT, self.sky);
        rules
    }
}
