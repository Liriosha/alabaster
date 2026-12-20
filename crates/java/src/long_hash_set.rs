const LONG_PHI: u64 = 0x9E37_79B9_7F4A_7C15;
const DEFAULT_TABLE: usize = 32;
const LOAD_FACTOR: f32 = 0.75;

#[derive(Clone, Debug)]
pub struct LongOpenHashSet {
    keys: Vec<i64>,
    contains_zero: bool,
    size: usize,
    max_fill: usize,
}

impl Default for LongOpenHashSet {
    fn default() -> Self {
        LongOpenHashSet {
            keys: vec![0; DEFAULT_TABLE],
            contains_zero: false,
            size: 0,
            max_fill: max_fill(DEFAULT_TABLE),
        }
    }
}

impl LongOpenHashSet {
    pub fn with_expected(expected: usize) -> LongOpenHashSet {
        let table = array_size(expected);
        LongOpenHashSet {
            keys: vec![0; table],
            contains_zero: false,
            size: 0,
            max_fill: max_fill(table),
        }
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    pub fn contains(&self, key: i64) -> bool {
        if key == 0 {
            return self.contains_zero;
        }
        let mask = self.keys.len() - 1;
        let mut pos = mix(key) & mask;
        while self.keys[pos] != 0 {
            if self.keys[pos] == key {
                return true;
            }
            pos = (pos + 1) & mask;
        }
        false
    }

    pub fn insert(&mut self, key: i64) -> bool {
        if key == 0 {
            if self.contains_zero {
                return false;
            }
            self.contains_zero = true;
        } else {
            let mask = self.keys.len() - 1;
            let mut pos = mix(key) & mask;
            while self.keys[pos] != 0 {
                if self.keys[pos] == key {
                    return false;
                }
                pos = (pos + 1) & mask;
            }
            self.keys[pos] = key;
        }
        let before = self.size;
        self.size += 1;
        if before >= self.max_fill {
            self.rehash(array_size(self.size + 1));
        }
        true
    }

    pub fn clear(&mut self) {
        if self.size == 0 {
            return;
        }
        self.size = 0;
        self.contains_zero = false;
        self.keys.fill(0);
    }

    pub fn iter(&self) -> impl Iterator<Item = i64> + '_ {
        let zero = self.contains_zero.then_some(0);
        zero.into_iter()
            .chain(self.keys.iter().rev().copied().filter(|&key| key != 0))
    }

    fn rehash(&mut self, table: usize) {
        let old = std::mem::replace(&mut self.keys, vec![0; table]);
        let mask = table - 1;
        for key in old.into_iter().rev().filter(|&key| key != 0) {
            let mut pos = mix(key) & mask;
            while self.keys[pos] != 0 {
                pos = (pos + 1) & mask;
            }
            self.keys[pos] = key;
        }
        self.max_fill = max_fill(table);
    }
}

fn mix(key: i64) -> usize {
    let h = (key as u64).wrapping_mul(LONG_PHI);
    let h = h ^ (h >> 32);
    ((h ^ (h >> 16)) as u32) as usize
}

fn array_size(expected: usize) -> usize {
    let needed = (expected as f32 / LOAD_FACTOR).ceil() as usize;
    needed.next_power_of_two().max(2)
}

fn max_fill(table: usize) -> usize {
    ((table as f32 * LOAD_FACTOR).ceil() as usize).min(table - 1)
}
