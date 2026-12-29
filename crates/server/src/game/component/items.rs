use calcite_brigadier::StringReader;
use calcite_codec::{DataResult, json_nbt};
use calcite_items::Context;
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use super::super::commands::{Message, exception_text, failure_at};
use super::decode::{Decoding, decode};
use super::encode::encode;

const DIALOGS: &str = "minecraft:dialog";

pub fn stored_text(tag: &Tag) -> DataResult<'_, Tag> {
    decode(&Decoding::new(), tag).map(|component| encode(&component))
}

pub fn registry_text<'a>(
    input: &'a JsonElement,
    named: &mut calcite_registries::Named,
) -> DataResult<'a, Tag> {
    let decoding = Decoding::new();
    let text = json_nbt::decode_json(input, |tag| {
        decode(&decoding, tag)
            .map(|component| encode(&component))
            .detach()
    });
    named.extend(decoding.take_named());
    text
}

pub fn install_text_codecs() {
    calcite_items::install_text_codec(stored_text);
    calcite_items::hashing::install_dialog_hasher(|dialog| {
        calcite_registries::hash_inline(DIALOGS, dialog)
    });
    calcite_registries::install_text_decoder(registry_text);
}

pub struct TextItems<'d> {
    pub decoding: &'d Decoding,
}

impl Context for TextItems<'_> {
    fn text<'a>(&self, tag: &'a Tag) -> DataResult<'a, Tag> {
        decode(self.decoding, tag).map(|component| encode(&component))
    }

    fn snbt(&self, text: &str) -> Result<Tag, String> {
        let mut reader = StringReader::new(text);
        let parsed =
            calcite_snbt::parse::<Message>(&mut reader).map_err(|error| exception_text(&error))?;
        reader.skip_whitespace();
        if reader.can_read() {
            return Err(exception_text(&failure_at(
                "argument.nbt.trailing",
                Vec::new(),
                &reader,
            )));
        }
        Ok(parsed)
    }
}
