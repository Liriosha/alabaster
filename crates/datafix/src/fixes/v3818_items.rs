use calcite_java::{double_to_string, float_to_string};
use calcite_nbt::{Compound, Tag};

use crate::fix::Cx;
use crate::fixes::v3818::dye_color_name;
use crate::fixes::v3818_item_parts as parts;
use crate::id::namespaced;
use crate::layout::Ty;
use crate::raw::strip;
use crate::read::reread;
use crate::tag::{
    boolean, compound, get, is_number, list_of, number_bool, number_byte, number_int, number_long,
    remove, set, string, text,
};

const BOOLEAN_BLOCK_STATE_PROPERTIES: [&str; 47] = [
    "attached",
    "bottom",
    "conditional",
    "disarmed",
    "drag",
    "enabled",
    "extended",
    "eye",
    "falling",
    "hanging",
    "has_bottle_0",
    "has_bottle_1",
    "has_bottle_2",
    "has_record",
    "has_book",
    "inverted",
    "in_wall",
    "lit",
    "locked",
    "occupied",
    "open",
    "persistent",
    "powered",
    "short",
    "signal_fire",
    "snowy",
    "triggered",
    "unstable",
    "waterlogged",
    "berries",
    "bloom",
    "shrieking",
    "can_summon",
    "up",
    "down",
    "north",
    "east",
    "south",
    "west",
    "slot_0_occupied",
    "slot_1_occupied",
    "slot_2_occupied",
    "slot_3_occupied",
    "slot_4_occupied",
    "slot_5_occupied",
    "cracked",
    "crafting",
];

const CONTAINERS: [&str; 15] = [
    "minecraft:shulker_box",
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:furnace",
    "minecraft:ender_chest",
    "minecraft:dispenser",
    "minecraft:dropper",
    "minecraft:brewing_stand",
    "minecraft:hopper",
    "minecraft:barrel",
    "minecraft:smoker",
    "minecraft:blast_furnace",
    "minecraft:campfire",
    "minecraft:chiseled_bookshelf",
    "minecraft:crafter",
];

const DEFAULT_DYE_COLOR: i32 = 10511680;

pub fn componentize(cx: &mut Cx) {
    let output = cx.output();
    cx.each(Ty::ItemStack, |stack| {
        if let Some(mut data) = StackData::read(stack) {
            fix_stack(&mut data);
            *stack = data.write();
        }
        reread(output, Ty::ItemStack, stack);
    });
}

pub struct StackData {
    pub item: String,
    count: i32,
    components: Compound,
    remainder: Tag,
    tag: Tag,
}

impl StackData {
    fn read(stack: &mut Tag) -> Option<StackData> {
        let item = namespaced(text(get(stack, "id"))?);
        let count = number_int(
            Some(get(stack, "Count").filter(|count| is_number(count))?),
            0,
        );
        let mut remainder = std::mem::replace(stack, Tag::Byte(0));
        remove(&mut remainder, "id");
        remove(&mut remainder, "Count");
        let tag = remove(&mut remainder, "tag").unwrap_or_else(empty);
        Some(StackData {
            item,
            count,
            components: Compound::new(),
            remainder,
            tag,
        })
    }

    pub fn is(&self, id: &str) -> bool {
        self.item == id
    }

    pub fn remove_tag(&mut self, key: &str) -> Option<Tag> {
        remove(&mut self.tag, key)
    }

    pub fn set_component(&mut self, ty: &str, value: Tag) {
        self.components.insert(ty.to_owned(), value);
    }

    pub fn move_tag_into(&mut self, from: &str, target: &mut Tag, to: &str) {
        if let Some(value) = self.remove_tag(from) {
            set(target, to, value);
        }
    }

    pub fn move_tag(&mut self, key: &str, ty: &str) {
        if let Some(value) = self.remove_tag(key) {
            self.set_component(ty, value);
        }
    }

    fn move_tag_unless(&mut self, key: &str, ty: &str, default: &Tag) {
        if let Some(value) = self.remove_tag(key)
            && value != *default
        {
            self.set_component(ty, value);
        }
    }

    pub fn fix_sub_tag(
        &mut self,
        key: &str,
        only_present: bool,
        fix: impl FnOnce(&mut StackData, Tag) -> Tag,
    ) {
        let value = get(&self.tag, key).cloned();
        if only_present && value.is_none() {
            return;
        }
        let fixed = fix(self, value.unwrap_or_else(empty));
        if is_empty(&fixed) {
            remove(&mut self.tag, key);
        } else {
            set(&mut self.tag, key, fixed);
        }
    }

    fn write(self) -> Tag {
        let mut components = self.components;
        if !is_empty(&self.tag) {
            components.insert("minecraft:custom_data".to_owned(), self.tag);
        }
        let mut stack = self.remainder;
        set(&mut stack, "id", Tag::String(self.item));
        set(&mut stack, "count", Tag::Int(self.count));
        if !components.is_empty() {
            set(&mut stack, "components", Tag::Compound(components));
        }
        stack
    }
}

pub fn empty() -> Tag {
    Tag::Compound(Compound::new())
}

pub fn is_empty(tag: &Tag) -> bool {
    matches!(tag, Tag::Compound(entries) if entries.is_empty())
}

pub fn hidden(component: &mut Tag, hide: bool) {
    if hide {
        set(component, "show_in_tooltip", boolean(false));
    }
}

fn fix_stack(stack: &mut StackData) {
    let hide_flags = number_int(stack.remove_tag("HideFlags").as_ref(), 0);
    let hides = |flag: i32| hide_flags & flag != 0;
    stack.move_tag_unless("Damage", "minecraft:damage", &Tag::Int(0));
    stack.move_tag_unless("RepairCost", "minecraft:repair_cost", &Tag::Int(0));
    stack.move_tag("CustomModelData", "minecraft:custom_model_data");
    if let Some(state) = stack.remove_tag("BlockStateTag") {
        stack.set_component("minecraft:block_state", block_state_tag(state));
    }
    stack.move_tag("EntityTag", "minecraft:entity_data");
    stack.fix_sub_tag("BlockEntityTag", false, |stack, block_entity| {
        let id = namespaced(text(get(&block_entity, "id")).unwrap_or(""));
        let block_entity = block_entity_tag(stack, block_entity, &id);
        if only_id(&block_entity) {
            empty()
        } else {
            block_entity
        }
    });
    stack.move_tag("BlockEntityTag", "minecraft:block_entity_data");
    if number_bool(stack.remove_tag("Unbreakable").as_ref(), false) {
        let mut unbreakable = empty();
        hidden(&mut unbreakable, hides(4));
        stack.set_component("minecraft:unbreakable", unbreakable);
    }
    parts::enchantments(stack, "Enchantments", "minecraft:enchantments", hides(1));
    if stack.is("minecraft:enchanted_book") {
        parts::enchantments(
            stack,
            "StoredEnchantments",
            "minecraft:stored_enchantments",
            hides(32),
        );
    }
    stack.fix_sub_tag("display", false, |stack, display| {
        display_tag(stack, display, hide_flags)
    });
    parts::block_predicates(stack, "CanDestroy", "minecraft:can_break", hides(8));
    parts::block_predicates(stack, "CanPlaceOn", "minecraft:can_place_on", hides(16));
    parts::attribute_modifiers(stack, hides(2));
    if let Some(mut trim) = stack.remove_tag("Trim") {
        hidden(&mut trim, hides(128));
        stack.set_component("minecraft:trim", trim);
    }
    if hides(32) {
        stack.set_component("minecraft:hide_additional_tooltip", empty());
    }
    parts::by_item(stack);
}

fn block_state_tag(state: Tag) -> Tag {
    match state {
        Tag::Compound(entries) => Tag::Compound(
            entries
                .into_iter()
                .map(|(key, value)| {
                    let value = block_state_value(&key, value);
                    (key, value)
                })
                .collect(),
        ),
        other => other,
    }
}

fn block_state_value(key: &str, value: Tag) -> Tag {
    if BOOLEAN_BLOCK_STATE_PROPERTIES.contains(&key) && is_number(&value) {
        return string(if number_bool(Some(&value), false) {
            "true"
        } else {
            "false"
        });
    }
    match value {
        Tag::Byte(number) => Tag::String(number.to_string()),
        Tag::Short(number) => Tag::String(number.to_string()),
        Tag::Int(number) => Tag::String(number.to_string()),
        Tag::Long(number) => Tag::String(number.to_string()),
        Tag::Float(number) => Tag::String(float_to_string(number)),
        Tag::Double(number) => Tag::String(double_to_string(number)),
        other => other,
    }
}

fn only_id(block_entity: &Tag) -> bool {
    let Tag::Compound(entries) = block_entity else {
        return false;
    };
    let others = entries.keys().filter(|key| *key != "id").count();
    if others > 1 {
        return false;
    }
    let mut probe = block_entity.clone();
    remove(&mut probe, "id");
    strip(&mut probe);
    is_empty(&probe)
}

fn block_entity_tag(stack: &mut StackData, mut block_entity: Tag, id: &str) -> Tag {
    if let Some(lock) = remove(&mut block_entity, "Lock") {
        stack.set_component("minecraft:lock", lock);
    }
    if let Some(loot_table) = get(&block_entity, "LootTable").cloned() {
        let mut loot = compound([("loot_table", loot_table)]);
        let seed = number_long(get(&block_entity, "LootTableSeed"), 0);
        if seed != 0 {
            set(&mut loot, "seed", Tag::Long(seed));
        }
        stack.set_component("minecraft:container_loot", loot);
        remove(&mut block_entity, "LootTable");
        remove(&mut block_entity, "LootTableSeed");
    }
    match id {
        "minecraft:skull" => move_out(
            stack,
            &mut block_entity,
            "note_block_sound",
            "minecraft:note_block_sound",
        ),
        "minecraft:decorated_pot" => {
            move_out(
                stack,
                &mut block_entity,
                "sherds",
                "minecraft:pot_decorations",
            );
            if let Some(item) = remove(&mut block_entity, "item") {
                stack.set_component(
                    "minecraft:container",
                    Tag::List(vec![compound([("slot", Tag::Int(0)), ("item", item)])]),
                );
            }
        }
        "minecraft:banner" => {
            move_out(
                stack,
                &mut block_entity,
                "patterns",
                "minecraft:banner_patterns",
            );
            if let Some(base) = remove(&mut block_entity, "Base").filter(is_number) {
                stack.set_component(
                    "minecraft:base_color",
                    string(dye_color_name(number_int(Some(&base), 0))),
                );
            }
        }
        "minecraft:beehive" => move_out(stack, &mut block_entity, "bees", "minecraft:bees"),
        id if CONTAINERS.contains(&id) => {
            let items: Vec<Tag> = list_of(remove(&mut block_entity, "Items").as_ref())
                .into_iter()
                .map(|mut item| {
                    let slot = i32::from(number_byte(get(&item, "Slot"), 0) as u8);
                    remove(&mut item, "Slot");
                    compound([("slot", Tag::Int(slot)), ("item", item)])
                })
                .collect();
            if !items.is_empty() {
                stack.set_component("minecraft:container", Tag::List(items));
            }
        }
        _ => {}
    }
    block_entity
}

fn move_out(stack: &mut StackData, block_entity: &mut Tag, key: &str, ty: &str) {
    if let Some(value) = remove(block_entity, key) {
        stack.set_component(ty, value);
    }
}

fn display_tag(stack: &mut StackData, mut display: Tag, hide_flags: i32) -> Tag {
    if let Some(name) = get(&display, "Name").filter(|name| strictly_valid_json(name)) {
        stack.set_component("minecraft:custom_name", name.clone());
    }
    if let Some(lore) = get(&display, "Lore") {
        let lines = list_of(Some(lore))
            .into_iter()
            .filter(strictly_valid_json)
            .collect();
        stack.set_component("minecraft:lore", Tag::List(lines));
    }
    let color = get(&display, "color")
        .filter(|color| is_number(color))
        .map(|color| number_int(Some(color), 0));
    let hide_dye = hide_flags & 64 != 0;
    if color.is_some() || hide_dye {
        let mut dyed = compound([("rgb", Tag::Int(color.unwrap_or(DEFAULT_DYE_COLOR)))]);
        hidden(&mut dyed, hide_dye);
        stack.set_component("minecraft:dyed_color", dyed);
    }
    if let Some(key) = text(get(&display, "LocName")) {
        let mut json = String::from("{\"translate\":");
        calcite_java::gson::push_string(&mut json, key, false);
        json.push('}');
        stack.set_component("minecraft:item_name", Tag::String(json));
    }
    if stack.is("minecraft:filled_map")
        && let Some(color) = remove(&mut display, "MapColor")
    {
        stack.set_component("minecraft:map_color", color);
    }
    for key in ["Name", "Lore", "color", "LocName"] {
        remove(&mut display, key);
    }
    display
}

fn strictly_valid_json(component: &Tag) -> bool {
    matches!(component, Tag::String(json) if calcite_java::json::parse_strict(json).is_ok())
}
