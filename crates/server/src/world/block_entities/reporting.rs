use super::{BlockEntity, type_name};

const PACKAGE: &str = "net.minecraft.world.level.block.entity";
const SUFFIX: &str = "BlockEntity";
const NAMESPACE: &str = "minecraft:";
const IRREGULAR: [(&str, &str); 11] = [
    (
        "mob_spawner",
        "net.minecraft.world.level.block.entity.SpawnerBlockEntity",
    ),
    (
        "piston",
        "net.minecraft.world.level.block.piston.PistonMovingBlockEntity",
    ),
    (
        "end_portal",
        "net.minecraft.world.level.block.entity.TheEndPortalBlockEntity",
    ),
    (
        "structure_block",
        "net.minecraft.world.level.block.entity.StructureBlockEntity",
    ),
    (
        "end_gateway",
        "net.minecraft.world.level.block.entity.TheEndGatewayBlockEntity",
    ),
    (
        "command_block",
        "net.minecraft.world.level.block.entity.CommandBlockEntity",
    ),
    (
        "chiseled_bookshelf",
        "net.minecraft.world.level.block.entity.ChiseledBookShelfBlockEntity",
    ),
    (
        "brushable_block",
        "net.minecraft.world.level.block.entity.BrushableBlockEntity",
    ),
    (
        "test_block",
        "net.minecraft.world.level.block.entity.TestBlockEntity",
    ),
    (
        "test_instance_block",
        "net.minecraft.world.level.block.entity.TestInstanceBlockEntity",
    ),
    (
        "vault",
        "net.minecraft.world.level.block.entity.vault.VaultBlockEntity",
    ),
];

impl BlockEntity {
    pub fn name_for_reporting(&self) -> String {
        let name = type_name(self.kind);
        let path = name.strip_prefix(NAMESPACE).unwrap_or(name);
        let class = match IRREGULAR.iter().find(|(irregular, _)| *irregular == path) {
            Some((_, class)) => (*class).to_owned(),
            None => format!("{PACKAGE}.{}{SUFFIX}", pascal_case(path)),
        };
        format!("{name} // {class}")
    }

    pub fn problem_path(&self) -> String {
        let [x, y, z] = self.pos;
        format!(
            "{}@BlockPos{{x={x}, y={y}, z={z}}}",
            self.name_for_reporting()
        )
    }
}

fn pascal_case(path: &str) -> String {
    path.split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + letters.as_str()
            })
        })
        .collect()
}
