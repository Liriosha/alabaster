use std::path::Path;
use std::time::Duration;

use calcite_data::Direction;

use super::commands::suggest;
use super::datapacks::{add_later, run_reloading};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::loot::run_giving;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const GIVE: &str = "loot give @s loot world:scored";
const MINE: &str = "loot give @s mine 5 -62 5";
const STEPS: &[&str] = &[
    "forceload add 0 0",
    "setblock 5 -62 5 dirt",
    "scoreboard objectives add points dummy",
    GIVE,
    MINE,
    "execute if predicate world:scored",
    "execute unless predicate world:scored",
    "execute if predicate world:storage",
    "scoreboard players set @s points 5",
    "scoreboard players set Global points 3",
    "data merge storage world:counts {iron:6b,chance:1.0d}",
    GIVE,
    MINE,
    "execute if predicate world:scored",
    "execute unless predicate world:scored",
    "execute if predicate world:storage run say stored",
    "execute if predicate world:missing",
    "execute as @e[type=!player] if predicate world:scored",
    "scoreboard objectives add other dummy",
    "scoreboard players set @s points 3",
    "scoreboard players set @s other 2",
    GIVE,
    "data modify storage world:counts iron set value 9.7f",
    "scoreboard players reset @s points",
    GIVE,
    "data modify storage world:counts iron set value \"text\"",
    "scoreboard objectives remove points",
    GIVE,
    "data modify storage world:counts iron set value [1,2]",
    "scoreboard players reset @s",
    GIVE,
];
const BROKEN: &[&str] = &["reload", GIVE];
const COMPUTED: &[&str] = &[
    "scoreboard objectives add points dummy",
    "compute default integer provider {type:\"minecraft:constant\",value:7}",
    "compute default integer provider world:triple",
    "scoreboard players set @s points 5",
    "compute default integer provider world:triple",
    "compute entity @s integer provider {type:\"minecraft:score\",target:\"target_entity\",score:\"points\"}",
    "compute default integer provider {type:\"minecraft:add\",inputs:[2147483647,1]}",
    "compute default integer provider {type:\"minecraft:div\",left:1,right:0}",
    "compute default integer provider {type:\"minecraft:pow\",base:0,exponent:0}",
    "compute default integer provider {type:\"minecraft:negate\",input:-2147483648}",
    "compute default float provider {type:\"minecraft:uniform\",min:0.5,max:0.5} 3",
    "compute default float provider {type:\"minecraft:constant\",value:2.0}",
    "compute default float provider {type:\"minecraft:div\",left:1.0,right:0.0}",
    "compute default float provider {type:\"minecraft:enchantment_level\",amount:{type:\"minecraft:linear\",base:2.0,per_level_above_first:3.0}}",
    "compute default float provider {type:\"minecraft:enchantment_level\",amount:{type:\"minecraft:lookup\",values:[],fallback:1.0}}",
    "compute default float provider {type:\"minecraft:enchantment_level\",amount:{type:\"minecraft:lookup\",values:[1.0],fallback:1.0}}",
    "compute default float provider {type:\"minecraft:enchantment_level\",amount:{type:\"minecraft:lookup\",values:[1.0,2.0],fallback:1.0}}",
    "compute default integer provider {type:\"minecraft:from_float\",input:{type:\"minecraft:enchantment_level\",amount:{type:\"minecraft:lookup\",values:[1.0,2.0,3.0],fallback:1.0}}}",
    "compute default float provider {type:\"minecraft:enchantment_level\",amount:{type:\"minecraft:fraction\",numerator:{type:\"minecraft:lookup\",values:[1.0],fallback:1.0},denominator:0.0}}",
    "data modify storage world:computed thrown set compute default float provider {type:\"minecraft:enchantment_level\",amount:{type:\"minecraft:lookup\",values:[1.0],fallback:1.0}}",
    "loot give @s loot {pools:[{rolls:1,entries:[{type:\"minecraft:item\",name:\"minecraft:iron_sword\",functions:[{function:\"minecraft:set_damage\",damage:{type:\"minecraft:enchantment_level\",amount:{type:\"minecraft:lookup\",values:[0.5],fallback:1.0}}}]}]}]}",
    "compute block 5 -62 5 integer provider {type:\"minecraft:conditional\",condition:{type:\"minecraft:match_block\",blocks:\"minecraft:dirt\"},on_true:1,on_false:0}",
    "compute default integer provider nope:missing",
    "compute default integer provider {type:\"minecraft:nope\"}",
    "compute default integer provider {type:\"minecraft:constant\",value:\"x\"}",
    "data modify storage world:computed whole set compute default integer provider {type:\"minecraft:constant\",value:3}",
    "data modify storage world:computed part set compute default float provider {type:\"minecraft:constant\",value:1.5}",
    "data modify storage world:computed broken set compute default integer provider {type:\"minecraft:div\",left:1,right:0}",
    "data get storage world:computed",
    "execute if predicate {type:\"minecraft:weather_check\",raining:false}",
    "execute if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{flags:{is_on_ground:true}}}",
    "execute if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{equipment:{}}}",
    "recipe give @s minecraft:blast_furnace",
    "advancement grant @s only minecraft:story/root",
    "execute if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{\"minecraft:type_specific/player\":{recipes:{\"minecraft:blast_furnace\":true}}}}",
    "execute if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{\"minecraft:type_specific/player\":{recipes:{\"minecraft:smoker\":true}}}}",
    "execute if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{\"minecraft:type_specific/player\":{advancements:{\"minecraft:story/root\":true}}}}",
    "execute if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{\"minecraft:type_specific/player\":{stats:[{type:\"minecraft:custom\",stat:\"minecraft:leave_game\",value:{max:0}}]}}}",
    "execute if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{\"minecraft:type_specific/player\":{stats:[{type:\"minecraft:custom\",stat:\"minecraft:leave_game\",value:{min:1}}]}}}",
    "summon marker 0 -60 0",
    "execute as @e[type=marker] if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{equipment:{}}}",
    "execute as @e[type=marker] unless predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{equipment:{}}}",
    "kill @e[type=marker]",
    "execute unless predicate {type:\"minecraft:random_chance\",chance:1.0}",
    "execute if predicate {type:\"minecraft:nope\"}",
    "execute if predicate {type:\"minecraft:entity_properties\",entity:\"this\",predicate:{\"minecraft:type_specific/player\":{recipes:{\"minecraft:smoker\":\"yes\",\"minecraft:blast_furnace\":true,furnace:2b}}}}",
    "execute if predicate {type:\"minecraft:weather_check\",raining:\"no\"}",
    "execute if predicate {type:\"minecraft:environment_attribute_check\",attribute:\"minecraft:gameplay/water_evaporates\",value:true}",
    "execute if predicate {type:\"minecraft:environment_attribute_check\",attribute:\"minecraft:gameplay/fast_lava\",value:false}",
    "execute if predicate {type:\"minecraft:environment_attribute_check\",attribute:\"minecraft:gameplay/bed_rule\",value:{can_sleep:\"when_dark\",can_set_spawn:\"always\",error_message:{translate:\"block.minecraft.bed.no_sleep\"}}}",
    "execute if predicate {type:\"minecraft:environment_attribute_check\",attribute:\"minecraft:gameplay/water_evaporates\",value:3}",
    "execute if predicate {type:\"minecraft:environment_attribute_check\",attribute:\"minecraft:nope\",value:true}",
    "execute if predicate {type:\"minecraft:environment_attribute_check\",value:true}",
    "execute if predicate {type:\"minecraft:environment_attribute_check\",attribute:\"minecraft:gameplay/turtle_egg_hatch_chance\",value:2.0}",
    "compute default float provider {type:\"minecraft:environment_attribute\",attribute:\"minecraft:visual/cloud_height\"}",
    "compute block 5 -62 5 float provider {type:\"minecraft:environment_attribute\",attribute:\"minecraft:visual/fog_end_distance\"}",
    "compute default float provider {type:\"minecraft:environment_attribute\",attribute:\"minecraft:gameplay/creature_world_gen_spawn_probability\"}",
    "compute default float provider {type:\"minecraft:environment_attribute\",attribute:\"minecraft:gameplay/bed_rule\"}",
    "compute default integer provider {type:\"minecraft:environment_attribute\",attribute:\"minecraft:visual/cloud_height\"}",
];

const FUELS: &[&str] = &[
    "tick freeze",
    "setblock 8 -60 12 furnace{Items:[{Slot:0b,id:\"minecraft:raw_iron\",count:2},{Slot:1b,id:\"minecraft:coal\",count:2}]}",
    "setblock 10 -60 12 furnace{CustomName:\"Kiln\",Items:[{Slot:0b,id:\"minecraft:raw_iron\",count:2},{Slot:1b,id:\"minecraft:coal\",count:2}]}",
    "setblock 12 -60 12 brewing_stand{Items:[{Slot:4b,id:\"minecraft:blaze_powder\",count:2}]}",
    "setblock 14 -60 12 composter[level=1]",
    "setblock 14 -59 12 hopper[facing=down]{Items:[{Slot:0b,id:\"minecraft:wheat_seeds\",count:1}]}",
    "setblock 16 -60 12 furnace{Items:[{Slot:0b,id:\"minecraft:raw_iron\",count:2},{Slot:1b,id:\"minecraft:stick\",count:2,components:{\"minecraft:cooking_fuel\":{burn_time:100,speed_multiplier:\"world:endless\"}}}]}",
    "setblock 18 -60 12 brewing_stand{Items:[{Slot:4b,id:\"minecraft:stick\",count:2,components:{\"minecraft:brewing_fuel\":{uses:\"world:broken\",speed_multiplier:\"world:endless\"}}}]}",
    "tick step 1",
    "data get block 16 -60 12",
    "data get block 18 -60 12",
    "data get block 8 -60 12",
    "data get block 10 -60 12",
    "data get block 12 -60 12 Fuel",
    "execute if block 14 -60 12 composter[level=2]",
    "fill 8 -60 12 18 -59 12 air",
    "tick unfreeze",
];

const ESCAPING: &[&str] = &[
    "setblock 5 -60 7 composter[level=1]",
    "tp @s 5.5 -60 5.5 0 30",
    "item replace entity @s weapon.mainhand with minecraft:stick[minecraft:compostable=\"world:escaped\"] 2",
];
const ESCAPED: &[&str] = &[
    "execute if block 5 -60 7 composter[level=1]",
    "execute if items entity @s weapon.mainhand minecraft:stick 2",
    "setblock 5 -60 7 air",
];
const SETTLE: Duration = Duration::from_millis(1500);

const FAR_CHUNK: &[&str] = &["forceload add 404 404"];
const LOADING: Duration = Duration::from_secs(1);
const FAR_BIOMES: &[&str] = &[
    "execute positioned 400 -60 400 if predicate {condition:\"minecraft:location_check\",predicate:{biomes:\"minecraft:plains\"}}",
    "execute positioned 400 -60 407 if predicate {condition:\"minecraft:location_check\",predicate:{biomes:\"minecraft:plains\"}}",
    "execute positioned 400 -57 415 if predicate {condition:\"minecraft:location_check\",predicate:{biomes:\"minecraft:plains\"}}",
    "execute positioned 415 -60 400 if predicate {condition:\"minecraft:location_check\",predicate:{biomes:\"minecraft:plains\"}}",
    "execute positioned 415 -58 415 if predicate {condition:\"minecraft:location_check\",predicate:{biomes:\"minecraft:plains\"}}",
    "execute positioned 408 -60 415 if predicate {condition:\"minecraft:location_check\",predicate:{biomes:\"minecraft:plains\"}}",
    "execute positioned 408 -60 400 if predicate {condition:\"minecraft:location_check\",predicate:{biomes:\"minecraft:desert\"}}",
    "execute positioned 420 -60 400 if predicate {condition:\"minecraft:location_check\",predicate:{biomes:\"minecraft:plains\"}}",
    "forceload remove 404 404",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let dirs = [pair.vanilla.dir.clone(), pair.ours.dir.clone()];
    let servers: [&Path; 2] = [dirs[0].as_path(), dirs[1].as_path()];
    let mut failures = compare_scenarios(
        (vanilla, None),
        (ours, None),
        "loot world",
        &[(OPERATOR, scored)],
    );
    add_later("loot-world", "broken", servers);
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "broken loot world",
        &[(OPERATOR, broken)],
    ));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "computed",
        &[(OPERATOR, computed)],
    ));
    failures
}

fn scored(session: &mut Session) {
    run_giving(session, STEPS, &[GIVE, MINE]);
    suggest(
        session,
        &[
            "/execute if predicate ",
            "/execute unless predicate world:s",
        ],
    );
}

fn computed(session: &mut Session) {
    run_reloading(session, COMPUTED);
    run_reloading(session, FUELS);
    session.transcript.confirm_teleports = true;
    run_reloading(session, ESCAPING);
    session.step(
        "composts a stick whose provider throws",
        &[Sequence::default().click(MAIN_HAND, [5, -60, 7], Direction::North, [0.5, 0.5, 0.0])],
        SETTLE,
    );
    run_reloading(session, ESCAPED);
    run_reloading(session, FAR_CHUNK);
    session.step("waits for the far chunk to load", &[], LOADING);
    run_reloading(session, FAR_BIOMES);
}

fn broken(session: &mut Session) {
    run_reloading(session, BROKEN);
}
