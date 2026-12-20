use std::net::SocketAddr;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETUP: &[&str] = &["gamerule random_tick_speed 0", "gamerule block_drops false"];

const SUPPORTED: &[&str] = &[
    "setblock 64 -60 52 stone",
    "setblock 64 -60 53 ladder[facing=south]",
    "setblock 64 -60 52 air",
    "setblock 66 -60 52 stone",
    "setblock 66 -60 53 oak_wall_sign[facing=south]",
    "setblock 66 -60 52 air",
    "setblock 68 -60 52 stone",
    "setblock 68 -59 52 oak_sign[rotation=4]",
    "setblock 68 -60 52 glass",
    "setblock 68 -60 52 air",
    "setblock 70 -58 52 stone",
    "setblock 70 -59 52 oak_hanging_sign",
    "setblock 70 -58 52 air",
    "setblock 71 -60 52 stone",
    "setblock 72 -60 52 oak_wall_hanging_sign[facing=north]",
    "setblock 71 -60 52 air",
    "setblock 74 -60 52 stone",
    "setblock 74 -59 52 lantern",
    "setblock 74 -60 52 oak_fence",
    "setblock 74 -60 52 air",
    "setblock 76 -58 52 stone",
    "setblock 76 -59 52 soul_lantern[hanging=true]",
    "setblock 76 -58 52 air",
    "setblock 78 -60 52 stone",
    "setblock 78 -59 52 white_carpet",
    "setblock 78 -60 52 glass",
    "setblock 79 -59 52 stone",
    "setblock 78 -60 52 air",
    "setblock 80 -60 52 stone",
    "setblock 80 -59 52 cake",
    "setblock 80 -60 52 oak_slab",
    "setblock 80 -60 52 air",
    "setblock 82 -60 52 stone",
    "setblock 82 -59 52 red_candle_cake",
    "setblock 82 -60 52 air",
    "setblock 84 -60 52 stone",
    "setblock 84 -59 52 potted_poppy",
    "setblock 84 -60 52 air",
];

const HANGING: &[&str] = &[
    "setblock 64 -60 56 stone",
    "setblock 65 -60 56 amethyst_cluster[facing=east]",
    "setblock 64 -60 56 air",
    "setblock 66 -60 56 stone",
    "setblock 66 -59 56 small_amethyst_bud[facing=up]",
    "setblock 66 -60 56 air",
    "setblock 68 -58 56 stone",
    "setblock 68 -59 56 hanging_roots",
    "setblock 68 -58 56 air",
    "setblock 70 -58 56 stone",
    "setblock 70 -59 56 spore_blossom",
    "setblock 70 -58 56 oak_slab[type=top]",
    "setblock 70 -58 56 air",
];

const MULTIFACE: &[&str] = &[
    "setblock 64 -60 43 stone",
    "setblock 65 -60 43 glow_lichen[west=true]",
    "setblock 64 -60 43 air",
    "setblock 66 -60 42 stone",
    "setblock 66 -60 43 glow_lichen[down=true,north=true]",
    "setblock 66 -60 42 air",
    "setblock 68 -60 42 oak_leaves[persistent=true]",
    "setblock 68 -60 43 sculk_vein[north=true,east=true]",
    "setblock 68 -60 42 oak_slab",
    "setblock 70 -60 42 glass",
    "setblock 70 -60 43 resin_clump[north=true,waterlogged=true]",
    "setblock 70 -60 42 oak_fence",
];

const GROWTHS: &[&str] = &[
    "setblock 64 -60 46 stone",
    "setblock 65 -60 46 shelf_mushroom[facing=east]",
    "setblock 64 -60 46 air",
    "setblock 66 -60 46 sea_pickle",
    "setblock 66 -61 46 oak_slab",
    "setblock 66 -61 46 air",
    "setblock 68 -58 46 stone",
    "setblock 68 -59 46 pale_hanging_moss",
    "setblock 68 -60 46 pale_hanging_moss",
    "setblock 68 -58 46 air",
];

const PORTAL: &[&str] = &[
    "fill 80 -60 40 83 -56 40 obsidian",
    "fill 81 -59 40 82 -57 40 nether_portal[axis=x]",
    "setblock 80 -58 40 stone",
    "fill 86 -60 40 86 -56 43 obsidian",
    "fill 86 -59 41 86 -57 42 nether_portal[axis=z]",
    "setblock 86 -60 41 air",
];

const MUSHROOMS: &[&str] = &[
    "setblock 64 -60 48 red_mushroom_block",
    "setblock 65 -60 48 red_mushroom_block",
    "setblock 64 -59 48 red_mushroom_block",
    "setblock 65 -59 48 mushroom_stem",
    "setblock 66 -60 48 brown_mushroom_block",
    "setblock 65 -60 48 brown_mushroom_block",
];

const COPPER_CHESTS: &[&str] = &[
    "setblock 65 -60 60 weathered_copper_chest[facing=south,type=left] strict",
    "setblock 64 -60 60 copper_chest[facing=south]",
    "setblock 65 -60 60 air",
    "setblock 68 -60 60 copper_chest[facing=north]",
    "setblock 69 -60 60 waxed_oxidized_copper_chest[facing=north,type=right] strict",
    "setblock 68 -60 60 copper_chest[facing=north]",
    "setblock 69 -60 60 chest[facing=north]",
];

const KEPT: &[&str] = &[
    "setblock 65 -60 71 stone",
    "setblock 65 -59 71 white_banner[rotation=8]{CustomName:\"Flag\",patterns:[{pattern:\"minecraft:stripe_top\",color:\"red\"}]}",
    "loot give @s mine 65 -59 71",
    "setblock 65 -60 71 air",
    "setblock 67 -59 70 stone",
    "setblock 67 -59 71 lime_wall_banner[facing=south]{patterns:[{pattern:\"minecraft:cross\",color:\"blue\"}]}",
    "loot give @s mine 67 -59 71",
    "setblock 67 -59 70 air",
    "setblock 70 -60 70 red_shulker_box{CustomName:\"Box\",Items:[{Slot:0b,id:\"minecraft:stone\",count:3},{Slot:5b,id:\"minecraft:dirt\",count:1}]}",
    "loot give @s mine 70 -60 70",
    "setblock 70 -60 70 air destroy",
    "setblock 70 -60 71 player_head{custom_name:\"Boss\",note_block_sound:\"block.note_block.bell\"}",
    "loot give @s mine 70 -60 71",
    "setblock 70 -60 71 air destroy",
    "setblock 70 -60 72 zombie_wall_head[facing=east]{custom_name:\"Zed\"}",
    "loot give @s mine 70 -60 72",
    "setblock 70 -60 72 air destroy",
];

const FROZEN: &[&str] = &[
    "tick freeze",
    "setblock 64 -60 64 lantern[waterlogged=true]",
    "setblock 66 -60 64 iron_chain[waterlogged=true]",
    "setblock 68 -60 64 oak_trapdoor[waterlogged=true]",
    "setblock 70 -60 64 copper_grate[waterlogged=true]",
    "setblock 72 -60 64 lightning_rod[waterlogged=true]",
    "setblock 74 -60 64 candle[waterlogged=true]",
    "setblock 76 -60 64 mangrove_roots[waterlogged=true]",
    "setblock 78 -60 64 ladder[facing=east,waterlogged=true]",
    "setblock 80 -60 64 amethyst_cluster[facing=east,waterlogged=true]",
    "setblock 82 -60 64 ender_chest[waterlogged=true]",
    "setblock 84 -60 64 oak_wall_sign[facing=east,waterlogged=true]",
    "setblock 86 -60 64 hanging_roots[waterlogged=true]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "attached",
        &[(OPERATOR, attach)],
    )
}

fn attach(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, SUPPORTED);
    run(session, HANGING);
    run(session, MULTIFACE);
    run(session, GROWTHS);
    run(session, PORTAL);
    run(session, MUSHROOMS);
    run(session, COPPER_CHESTS);
    run(session, KEPT);
    run(session, FROZEN);
}
