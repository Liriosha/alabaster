use calcite_data::{identifier, registry};
use calcite_nbt::{Compound, Tag};

const INDICES: &str = "Indices";
const SIDES: &str = "Sides";
const BLOCK_TICKS: &str = "neighbor_block_ticks";
const FLUID_TICKS: &str = "neighbor_fluid_ticks";
const BLOCKS: (&str, &str) = ("minecraft:block", "minecraft:air");
const FLUIDS: (&str, &str) = ("minecraft:fluid", "minecraft:empty");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Side {
    pub const ALL: [Side; 8] = [
        Side::North,
        Side::NorthEast,
        Side::East,
        Side::SouthEast,
        Side::South,
        Side::SouthWest,
        Side::West,
        Side::NorthWest,
    ];

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NeighborTick {
    pub kind: String,
    pub pos: [i32; 3],
    pub delay: i32,
    pub priority: i32,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct UpgradeData {
    pub indices: Vec<Option<Vec<i32>>>,
    pub sides: u8,
    pub block_ticks: Vec<NeighborTick>,
    pub fluid_ticks: Vec<NeighborTick>,
}

impl UpgradeData {
    pub fn read(tag: &Compound, section_count: usize) -> UpgradeData {
        let indices = (0..section_count)
            .map(|index| {
                let saved = tag.compound(INDICES)?;
                saved.int_array(&index.to_string()).map(<[i32]>::to_vec)
            })
            .collect();
        let sides = tag.get(SIDES).and_then(Tag::int_value).unwrap_or(0);
        UpgradeData {
            indices,
            sides: (sides & 0xff) as u8,
            block_ticks: read_ticks(tag.list(BLOCK_TICKS), BLOCKS),
            fluid_ticks: read_ticks(tag.list(FLUID_TICKS), FLUIDS),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.indices.iter().all(Option::is_none) && self.sides == 0
    }

    pub fn has_side(&self, side: Side) -> bool {
        self.sides & side.bit() != 0
    }

    pub fn remove_side(&mut self, side: Side) -> bool {
        let had = self.has_side(side);
        self.sides &= !side.bit();
        had
    }

    pub fn write(&self) -> Compound {
        let mut tag = Compound::new();
        let mut indices = Compound::new();
        for (index, coordinates) in self.indices.iter().enumerate() {
            if let Some(coordinates) = coordinates
                .as_ref()
                .filter(|coordinates| !coordinates.is_empty())
            {
                indices.insert(index.to_string(), Tag::IntArray(coordinates.clone()));
            }
        }
        if !indices.is_empty() {
            tag.insert(INDICES.to_owned(), Tag::Compound(indices));
        }
        tag.insert(SIDES.to_owned(), Tag::Byte(self.sides as i8));
        for (key, ticks) in [
            (BLOCK_TICKS, &self.block_ticks),
            (FLUID_TICKS, &self.fluid_ticks),
        ] {
            if !ticks.is_empty() {
                tag.insert(
                    key.to_owned(),
                    Tag::List(ticks.iter().map(write_tick).collect()),
                );
            }
        }
        tag.into_java_order()
    }
}

fn read_ticks(saved: Option<&[Tag]>, types: (&str, &str)) -> Vec<NeighborTick> {
    let Some(saved) = saved else {
        return Vec::new();
    };
    saved
        .iter()
        .map(|tick| read_tick(tick, types))
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn registered((registry_name, default): (&str, &str), name: &str) -> String {
    let known = |name: &String| {
        registry(registry_name).is_some_and(|entries| entries.id_of(name).is_some())
    };
    identifier::parse(name)
        .filter(known)
        .unwrap_or_else(|| default.to_owned())
}

fn read_tick(saved: &Tag, types: (&str, &str)) -> Option<NeighborTick> {
    let Tag::Compound(saved) = saved else {
        return None;
    };
    Some(NeighborTick {
        kind: registered(types, saved.string("i")?),
        pos: [saved.int("x")?, saved.int("y")?, saved.int("z")?],
        delay: saved.int("t")?,
        priority: saved.int("p")?,
    })
}

fn write_tick(tick: &NeighborTick) -> Tag {
    let mut tag = Compound::new();
    tag.insert("i".to_owned(), Tag::String(tick.kind.clone()));
    let [x, y, z] = tick.pos;
    for (key, value) in [
        ("x", x),
        ("y", y),
        ("z", z),
        ("t", tick.delay),
        ("p", tick.priority),
    ] {
        tag.insert(key.to_owned(), Tag::Int(value));
    }
    Tag::Compound(tag)
}
