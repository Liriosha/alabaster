use std::sync::LazyLock;

use calcite_data::{BucketKind, FluidType, bucket, empty_bucket, item_interaction};
use calcite_items::ItemStack;

use super::super::Level;
use super::super::blocks::item_named;
use super::tools::Sheared;
use super::{DISPENSE_FAILED, DISPENSE_SMOKE, DISPENSED, Dispensed, Reach, Source};

const ENTITY_DATA: &str = "minecraft:entity_data";
const ITEM_REGISTRY: &str = "minecraft:item";
const SULFUR_CUBE_SWALLOWABLE: &str = "minecraft:sulfur_cube_swallowable";

fn has_item_tag(item: u32, tag: &str) -> bool {
    calcite_data::tags()
        .get(ITEM_REGISTRY, tag)
        .is_some_and(|members| members.contains(&item))
}

pub(super) struct Items {
    pub bucket: u32,
    pub glass_bottle: u32,
    pub honey_bottle: u32,
    pub glowstone: u32,
    pub shears: u32,
    pub tnt: u32,
    pub flint_and_steel: u32,
    pub honeycomb: u32,
    pub potion: u32,
    pub powder_snow_bucket: u32,
    pub bone_meal: u32,
}

pub(super) static ITEMS: LazyLock<Items> = LazyLock::new(|| Items {
    bucket: empty_bucket(),
    glass_bottle: item_named("minecraft:glass_bottle"),
    honey_bottle: item_named("minecraft:honey_bottle"),
    glowstone: item_named("minecraft:glowstone"),
    shears: item_named("minecraft:shears"),
    tnt: item_named("minecraft:tnt"),
    flint_and_steel: item_named("minecraft:flint_and_steel"),
    honeycomb: item_named("minecraft:honeycomb"),
    potion: item_named("minecraft:potion"),
    powder_snow_bucket: item_named("minecraft:powder_snow_bucket"),
    bone_meal: item_named("minecraft:bone_meal"),
});

enum Behavior {
    Default,
    FilledBucket(FluidType),
    PowderSnow,
    EmptyBucket,
    GlassBottle,
    Potion,
    Glowstone,
    Shears,
    Tnt,
    FlintAndSteel,
    Honeycomb,
    BoneMeal,
    ShulkerBox,
    Equipment,
    Swallowable,
    Registered,
}

pub(super) struct Done {
    pub kept: ItemStack,
    pub success: bool,
}

impl Done {
    pub fn ok(kept: ItemStack) -> Done {
        Done {
            kept,
            success: true,
        }
    }

    pub fn failed(kept: ItemStack) -> Done {
        Done {
            kept,
            success: false,
        }
    }
}

fn behavior(stack: &ItemStack) -> Behavior {
    let items = &*ITEMS;
    match stack.item {
        item if item == items.bucket => return Behavior::EmptyBucket,
        item if item == items.glass_bottle => return Behavior::GlassBottle,
        item if item == items.glowstone => return Behavior::Glowstone,
        item if item == items.shears => return Behavior::Shears,
        item if item == items.tnt => return Behavior::Tnt,
        item if item == items.flint_and_steel => return Behavior::FlintAndSteel,
        item if item == items.honeycomb => return Behavior::Honeycomb,
        item if item == items.potion => return Behavior::Potion,
        item if item == items.powder_snow_bucket => return Behavior::PowderSnow,
        item if item == items.bone_meal => return Behavior::BoneMeal,
        _ => {}
    }
    if let Some(filled) = bucket(stack.item)
        .filter(|filled| filled.kind == BucketKind::Plain && !filled.fluid.is_empty())
    {
        return Behavior::FilledBucket(filled.fluid);
    }
    if super::placing::is_shulker_box(stack) {
        return Behavior::ShulkerBox;
    }
    let interaction = item_interaction(stack.item);
    if interaction.has_dispense_behavior {
        return Behavior::Registered;
    }
    if stack.equippable().is_some() {
        return Behavior::Equipment;
    }
    if has_item_tag(stack.item, SULFUR_CUBE_SWALLOWABLE) {
        return Behavior::Swallowable;
    }
    if interaction.spawn_egg && stack.component(ENTITY_DATA).is_some() {
        return Behavior::Registered;
    }
    Behavior::Default
}

impl Level {
    pub(in crate::world) fn dispense_item(
        &mut self,
        source: Source,
        stack: ItemStack,
    ) -> Dispensed {
        let done = match behavior(&stack) {
            Behavior::Default => Some(Done::ok(self.spit(source, stack))),
            Behavior::FilledBucket(fluid) => {
                Some(self.dispense_filled_bucket(source, fluid, stack))
            }
            Behavior::PowderSnow => Some(self.dispense_powder_snow(source, stack)),
            Behavior::EmptyBucket => Some(self.dispense_empty_bucket(source, stack)),
            Behavior::GlassBottle => self.dispense_glass_bottle(source, stack),
            Behavior::Potion => Some(self.dispense_potion(source, stack)),
            Behavior::Glowstone => Some(self.dispense_glowstone(source, stack)),
            Behavior::Shears => match self.dispense_shears(source, stack) {
                Sheared::Hive(done) => Some(done),
                Sheared::Elsewhere(stack) => {
                    return self.defer_to_entities(source, stack, Reach::Shear);
                }
            },
            Behavior::Equipment => return self.defer_to_entities(source, stack, Reach::Equip),
            Behavior::ShulkerBox => return self.defer_to_entities(source, stack, Reach::Place),
            Behavior::Registered => {
                return self.defer_to_entities(source, stack, Reach::Registered);
            }
            Behavior::Swallowable => return self.defer_to_entities(source, stack, Reach::Swallow),
            Behavior::Tnt => return self.defer_to_entities(source, stack, Reach::Tnt),
            Behavior::FlintAndSteel => return self.defer_to_entities(source, stack, Reach::Ignite),
            Behavior::Honeycomb => Some(self.dispense_honeycomb(source, stack)),
            Behavior::BoneMeal => self.dispense_bone_meal(source, stack),
        };
        let Some(done) = done else {
            return Dispensed::Unported;
        };
        self.dispensed(source, done.success);
        Dispensed::Kept(done.kept)
    }

    pub(super) fn dispensed(&mut self, source: Source, success: bool) {
        self.dispense_click(source, if success { DISPENSED } else { DISPENSE_FAILED });
    }

    pub(super) fn dispense_click(&mut self, source: Source, event: i32) {
        self.level_event(event, source.pos, 0);
        self.level_event(DISPENSE_SMOKE, source.pos, source.facing as i32);
    }

    pub(super) fn dispense_default(&mut self, source: Source, stack: ItemStack) -> ItemStack {
        let kept = self.spit(source, stack);
        self.dispensed(source, true);
        kept
    }
}
