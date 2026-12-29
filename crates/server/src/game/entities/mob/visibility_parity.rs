use calcite_data::entity_type_id;
use calcite_items::{EquipmentSlot, ItemStack, Patch};
use calcite_parity::{compare_lines, run_java};

use super::visibility::visibility_percent;
use super::{create_mob, mob_mut};
use crate::game::entities::data::{INVISIBLE_FLAG, SHIFT_KEY_FLAG};

const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");
const HEADS: [Option<&str>; 6] = [
    None,
    Some("minecraft:leather_helmet"),
    Some("minecraft:skeleton_skull"),
    Some("minecraft:zombie_head"),
    Some("minecraft:creeper_head"),
    Some("minecraft:piglin_head"),
];
const VIEWERS: [&str; 5] = [
    "minecraft:skeleton",
    "minecraft:zombie",
    "minecraft:piglin",
    "minecraft:piglin_brute",
    "minecraft:creeper",
];

fn stack(name: Option<&str>) -> Option<ItemStack> {
    let item = calcite_data::registry("minecraft:item")?.id_of(name?)?;
    Some(ItemStack::new(item as u32, 1, Patch::default()))
}

fn bits(value: f64) -> String {
    (value.to_bits() as i64).to_string()
}

#[test]
fn mob_visibility_matches_vanilla() {
    let zombie = entity_type_id("minecraft:zombie").expect("vanilla has zombies");
    let mut entity = create_mob(zombie, 1).expect("zombies can be created");
    let viewers: Vec<usize> = VIEWERS
        .iter()
        .map(|name| entity_type_id(name).expect("vanilla has the viewer"))
        .collect();
    let mut ours = Vec::new();
    for flags in 0..4 {
        for (head, item) in HEADS.iter().enumerate() {
            for armor in 0..4 {
                for held in 0..2 {
                    entity.data.set_flag(SHIFT_KEY_FLAG, flags & 1 != 0);
                    entity.data.set_flag(INVISIBLE_FLAG, flags & 2 != 0);
                    let mob = mob_mut(&mut entity.behavior);
                    mob.equipment.set(EquipmentSlot::Head, stack(*item));
                    mob.equipment.set(
                        EquipmentSlot::Chest,
                        stack((armor & 1 != 0).then_some("minecraft:leather_chestplate")),
                    );
                    mob.equipment.set(
                        EquipmentSlot::Feet,
                        stack((armor & 2 != 0).then_some("minecraft:iron_boots")),
                    );
                    mob.equipment.set(
                        EquipmentSlot::OffHand,
                        stack((held != 0).then_some("minecraft:skeleton_skull")),
                    );
                    let state = super::state(&entity).expect("a zombie is a mob");
                    let mut line = format!(
                        "{flags} {head} {armor} {held} none={}",
                        bits(visibility_percent(&entity, state, None))
                    );
                    for &viewer in &viewers {
                        line.push_str(&format!(
                            " {}",
                            bits(visibility_percent(&entity, state, Some(viewer)))
                        ));
                    }
                    ours.push(line);
                }
            }
        }
    }
    let vanilla = run_java(MANIFEST_DIR, "tests/VisibilityParity.java", &[], &[]);
    compare_lines(&vanilla, &ours);
}
