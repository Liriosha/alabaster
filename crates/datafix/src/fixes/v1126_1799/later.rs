use calcite_nbt::Tag;

use super::{text_json, update_each};
use crate::fix::{Cx, has_id};
use crate::id::namespaced;
use crate::layout::Ty;
use crate::read::reread;
use crate::tables::{
    ENCHANTMENTS, NAMEABLE_BLOCK_ENTITIES, PAINTING_MOTIVES, STRUCTURE_TEMPLATE_RENAMES,
};
use crate::tag::{
    boolean, get, get_mut, number_byte, number_int, remove, set, stream, string, text,
};

pub fn item_frames(cx: &mut Cx) {
    cx.entity("minecraft:item_frame", |frame| {
        let facing = match number_byte(get(frame, "Facing"), 0) {
            0 => 3,
            1 => 4,
            3 => 5,
            _ => 2,
        };
        set(frame, "Facing", Tag::Byte(facing));
    });
}

pub fn entity_custom_names(cx: &mut Cx) {
    let output = cx.output();
    cx.each(Ty::Entity, |entity| {
        let Some(Tag::String(name)) = get(entity, "CustomName") else {
            return;
        };
        if name.is_empty() {
            remove(entity, "CustomName");
            reread(output, Ty::Entity, entity);
        } else if !has_id(entity, "minecraft:commandblock_minecart") {
            let json = text_json(name);
            set(entity, "CustomName", Tag::String(json));
        }
    });
}

pub fn item_custom_names(cx: &mut Cx) {
    cx.each(Ty::ItemStack, |stack| {
        if let Some(Tag::String(name)) = get_mut(stack, "tag")
            .and_then(|tag| get_mut(tag, "display"))
            .and_then(|display| get_mut(display, "Name"))
        {
            *name = text_json(name);
        }
    });
}

pub fn fix_tag_custom_name(tag: &mut Tag) {
    match text(get(tag, "CustomName")).unwrap_or("") {
        "" => {
            remove(tag, "CustomName");
        }
        name => {
            let json = text_json(name);
            set(tag, "CustomName", Tag::String(json));
        }
    }
}

pub fn block_entity_custom_names(cx: &mut Cx) {
    let output = cx.output();
    cx.each(Ty::BlockEntity, |block_entity| {
        let id = text(get(block_entity, "id")).map(namespaced);
        if id.is_none_or(|id| NAMEABLE_BLOCK_ENTITIES.contains(&id.as_str())) {
            fix_tag_custom_name(block_entity);
            reread(output, Ty::BlockEntity, block_entity);
        }
    });
}

pub fn command_block_names(cx: &mut Cx) {
    let output = cx.output();
    cx.block_entity("minecraft:command_block", |block| {
        fix_tag_custom_name(block);
        reread(output, Ty::BlockEntity, block);
    });
}

pub fn command_minecart_names(cx: &mut Cx) {
    cx.entity("minecraft:commandblock_minecart", |minecart| {
        if let Some(Tag::String(name)) = get_mut(minecart, "CustomName") {
            *name = text_json(name);
        }
    });
}

pub fn painting_motives(cx: &mut Cx) {
    cx.entity("minecraft:painting", |painting| {
        if let Some(Tag::String(motive)) = get_mut(painting, "Motive") {
            let lower = motive.to_lowercase();
            let renamed = PAINTING_MOTIVES
                .iter()
                .find(|(old, _)| *old == lower)
                .map_or(lower.as_str(), |(_, new)| *new);
            *motive = namespaced(renamed);
        }
    });
}

pub fn colorless_shulkers(cx: &mut Cx) {
    cx.entity("minecraft:shulker", |shulker| {
        if number_int(get(shulker, "Color"), 0) == 10 {
            set(shulker, "Color", Tag::Byte(16));
        }
    });
}

fn is_igloo_piece(piece: &Tag) -> bool {
    text(get(piece, "id")) == Some("Iglu")
}

pub fn igloo_metadata(cx: &mut Cx) {
    cx.each(Ty::StructureFeature, |structure| {
        let Some(children) = get(structure, "Children").and_then(stream) else {
            return;
        };
        if children.iter().all(is_igloo_piece) {
            set(structure, "id", string("Igloo"));
            remove(structure, "Children");
        } else if let Some(Tag::List(children)) = get_mut(structure, "Children") {
            children.retain(|child| !is_igloo_piece(child));
        }
    });
}

pub fn structure_templates(cx: &mut Cx) {
    cx.each(Ty::StructureFeature, |structure| {
        let id = text(get(structure, "id")).unwrap_or("").to_owned();
        let Some(children) = get_mut(structure, "Children") else {
            return;
        };
        let mut fixed = stream(children).unwrap_or_default();
        if let Some((_, piece, renames)) = STRUCTURE_TEMPLATE_RENAMES
            .iter()
            .find(|(name, _, _)| *name == id)
        {
            for child in fixed
                .iter_mut()
                .filter(|child| text(get(child, "id")).unwrap_or("") == *piece)
            {
                let template = text(get(child, "Template")).unwrap_or("").to_owned();
                let renamed = renames
                    .iter()
                    .find(|(old, _)| *old == template)
                    .map_or(template.as_str(), |(_, new)| *new);
                set(child, "Template", string(renamed));
            }
        }
        if !matches!(
            children,
            Tag::ByteArray(_) | Tag::IntArray(_) | Tag::LongArray(_)
        ) {
            *children = Tag::List(fixed);
        }
    });
}

fn enchantment_ids(list: &mut Tag) {
    update_each(list, |enchantment| {
        let id = number_int(get(enchantment, "id"), 0);
        let name = ENCHANTMENTS
            .iter()
            .find(|(key, _)| *key == id)
            .map_or("null", |(_, name)| *name);
        set(enchantment, "id", string(name));
    });
}

pub fn enchantment_names(cx: &mut Cx) {
    cx.each(Ty::ItemStack, |stack| {
        let Some(tag) = get_mut(stack, "tag") else {
            return;
        };
        if let Some(mut enchantments) = get(tag, "ench")
            .filter(|ench| stream(ench).is_some())
            .cloned()
        {
            enchantment_ids(&mut enchantments);
            remove(tag, "ench");
            set(tag, "Enchantments", enchantments);
        }
        if let Some(stored) = get_mut(tag, "StoredEnchantments") {
            enchantment_ids(stored);
        }
    });
}

pub fn keep_packed(cx: &mut Cx) {
    cx.block_entity("DUMMY", |block_entity| {
        set(block_entity, "keepPacked", boolean(true))
    });
}
