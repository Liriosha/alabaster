use calcite_codec::nbt_json::decode_nbt;
use calcite_nbt::Tag;

use crate::{IntProvider, LootCondition, LootFloat, LootFunction, LootTable, SlotSource};

use super::LootDecoder;
use super::numbers::direct;

impl LootDecoder {
    pub fn inline_predicate(&self, tag: &Tag) -> Result<LootCondition, String> {
        decode_nbt(tag, |input| self.predicate(input))
    }

    pub fn inline_int(&self, tag: &Tag) -> Result<IntProvider, String> {
        decode_nbt(tag, |input| direct(input, &self.references).into_result())
    }

    pub fn inline_slot_source(&self, tag: &Tag) -> Result<SlotSource, String> {
        decode_nbt(tag, |input| {
            super::slots::direct(input, &self.references).into_result()
        })
    }

    pub fn inline_modifier(&self, tag: &Tag) -> Result<LootFunction, String> {
        decode_nbt(tag, |input| self.modifier(input))
    }

    pub fn inline_table(&self, tag: &Tag) -> Result<LootTable, String> {
        decode_nbt(tag, |input| self.table("", input))
    }

    pub fn inline_float(&self, tag: &Tag) -> Result<LootFloat, String> {
        decode_nbt(tag, |input| direct(input, &self.references).into_result())
    }
}
