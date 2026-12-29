use calcite_nbt::Tag;

use super::tables::{IntProvider, LootFloat};
pub use calcite_data::ContainerKind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListOperation {
    ReplaceAll,
    ReplaceSection { offset: usize, size: Option<usize> },
    Insert { offset: usize },
    Append,
}

pub struct ListEdit<T> {
    pub values: Box<[T]>,
    pub operation: ListOperation,
}

pub struct CustomModelEdit {
    pub floats: Option<ListEdit<LootFloat>>,
    pub flags: Option<ListEdit<bool>>,
    pub strings: Option<ListEdit<Box<str>>>,
    pub colors: Option<ListEdit<IntProvider>>,
}

pub struct ExplosionEdit {
    pub shape: Option<Tag>,
    pub colors: Option<Tag>,
    pub fade_colors: Option<Tag>,
    pub trail: Option<bool>,
    pub twinkle: Option<bool>,
}

pub struct BookCover {
    pub title: Option<Tag>,
    pub author: Option<Box<str>>,
    pub generation: Option<i32>,
}

pub struct AttributeEdit {
    pub id: Box<str>,
    pub attribute: Box<str>,
    pub operation: &'static str,
    pub amount: LootFloat,
    pub slots: Box<[&'static str]>,
}

pub enum ItemEdit {
    ToggleTooltips(Box<[(Box<str>, bool)]>),
    CustomModelData(CustomModelEdit),
    RandomDyes(IntProvider),
    RandomPotion(Option<Box<[u32]>>),
    BannerPatterns {
        patterns: Tag,
        append: bool,
    },
    Fireworks {
        explosions: Option<ListEdit<Tag>>,
        flight_duration: Option<i32>,
    },
    FireworkExplosion(ExplosionEdit),
    BookCover(BookCover),
    WritablePages(ListEdit<Tag>),
    WrittenPages(ListEdit<Tag>),
    Lore {
        lines: ListEdit<Tag>,
        entity: Option<super::tables::EntityTarget>,
        text: Option<super::texts::SharedText>,
    },
    ContainerLootTable {
        table: Box<str>,
        seed: i64,
    },
    Attributes {
        modifiers: Box<[AttributeEdit]>,
        replace: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContextSource {
    Entity(super::tables::EntityTarget),
    BlockEntity,
    Tool,
}

pub enum NbtSource {
    Storage(Box<str>),
    Context(ContextSource),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MergeStrategy {
    Replace,
    Append,
    Merge,
}

pub struct CopyOperation {
    pub source: Box<str>,
    pub target: Box<str>,
    pub strategy: MergeStrategy,
}
