use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Fields};
use calcite_data::CraftedStack;
use calcite_java::json::JsonElement;
use calcite_loot::decode::LootDecoder;
use calcite_loot::decode::holders::identifier;
use calcite_nbt::Tag;
use calcite_protocol::write_varint;
use calcite_recipes::{enumerated, item_template, write_stack};

use crate::definition::AdvancementDisplay;
use crate::wire::identifier as write_identifier;

const FRAMES: &[&str] = &["task", "challenge", "goal"];

pub struct DecodedDisplay {
    pub icon: CraftedStack,
    pub title: Tag,
    pub description: Tag,
    pub background: Option<String>,
    pub frame: u8,
    pub show_toast: bool,
    pub announce_to_chat: bool,
    pub hidden: bool,
}

pub fn display<'a>(
    input: &'a JsonElement,
    decoder: &LootDecoder,
) -> DataResult<'a, DecodedDisplay> {
    json::map(input).flat_map(|members| fields(members, decoder))
}

fn fields<'a>(members: &'a Members, decoder: &LootDecoder) -> DataResult<'a, DecodedDisplay> {
    let mut fields = Fields::new();
    let icon = fields.take(json::field(members, "icon", item_template));
    let title = fields.take(json::field(members, "title", |input| decoder.text(input)));
    let description = fields.take(json::field(members, "description", |input| {
        decoder.text(input)
    }));
    let background = fields.take(json::optional_field(members, "background", identifier));
    let frame = fields.take(json::defaulted_field(
        members,
        "frame",
        || 0,
        |input| enumerated(input, FRAMES),
    ));
    let show_toast = fields.take(json::defaulted_field(
        members,
        "show_toast",
        || true,
        json::boolean,
    ));
    let announce_to_chat = fields.take(json::defaulted_field(
        members,
        "announce_to_chat",
        || true,
        json::boolean,
    ));
    let hidden = fields.take(json::defaulted_field(
        members,
        "hidden",
        || false,
        json::boolean,
    ));
    fields.finish(|| {
        Some(DecodedDisplay {
            icon: icon?,
            title: title?,
            description: description?,
            background: background?,
            frame: frame? as u8,
            show_toast: show_toast?,
            announce_to_chat: announce_to_chat?,
            hidden: hidden?,
        })
    })
}

impl DecodedDisplay {
    pub fn write(&self, out: &mut Vec<u8>) {
        calcite_nbt::write_any(Some(&self.title), out);
        calcite_nbt::write_any(Some(&self.description), out);
        write_stack(out, &self.icon);
        write_varint(out, i32::from(self.frame));
        let flags = i32::from(self.background.is_some())
            | (i32::from(self.show_toast) << 1)
            | (i32::from(self.hidden) << 2);
        out.extend_from_slice(&flags.to_be_bytes());
        if let Some(background) = &self.background {
            write_identifier(out, background);
        }
    }

    pub fn into_display(self) -> AdvancementDisplay {
        AdvancementDisplay {
            frame: self.frame,
            hidden: self.hidden,
            announce_to_chat: self.announce_to_chat,
            title: self.title,
            description: self.description,
        }
    }
}
