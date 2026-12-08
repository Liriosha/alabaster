use calcite_nbt::Compound;

#[derive(Clone, Debug, PartialEq)]
pub enum BlockEntity {
    Pending,
    Container {
        kind: u16,
        loot_table: Option<(&'static str, i64)>,
    },
    Spawner {
        entity: Option<&'static str>,
    },
    Beehive {
        bees: Vec<i32>,
    },
    Gateway {
        exit: Option<[i32; 3]>,
        exact: bool,
    },
    Other(u16),
    Loaded {
        kind: u16,
        data: Box<Compound>,
    },
}
