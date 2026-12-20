use std::net::SocketAddr;
use std::time::Duration;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "drop-chances";

const SETTLING: Duration = Duration::from_secs(2);
const SETUP: &[&str] = &["gamemode creative", "tp @s 40.5 -60 40.5"];
const HELMET: &[&str] = &[
    "item replace entity @s armor.head with leather_helmet[enchantments={\"drops:plunder\":1}]",
    "summon bat 54.5 -60 54.5 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:empty\",equipment:{mainhand:{id:\"minecraft:stick\"}},drop_chances:{mainhand:2.0f}}",
    "damage @e[type=bat,limit=1] 100 minecraft:player_attack by @s",
];
const CHESTPLATE: &[&str] = &[
    "item replace entity @s armor.head with air",
    "item replace entity @s armor.chest with leather_chestplate[enchantments={\"drops:keeper\":1}]",
    "summon bat 54.5 -60 54.5 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:empty\",equipment:{mainhand:{id:\"minecraft:blaze_rod\"}},drop_chances:{mainhand:2.0f}}",
    "damage @e[type=bat,limit=1] 100 minecraft:player_attack by @s",
];
const BOOTS: &[&str] = &[
    "item replace entity @s armor.chest with air",
    "item replace entity @s armor.feet with leather_boots[enchantments={\"drops:handed\":1}]",
    "summon bat 54.5 -60 54.5 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:empty\",equipment:{mainhand:{id:\"minecraft:bone\"}},drop_chances:{mainhand:2.0f}}",
    "damage @e[type=bat,limit=1] 100 minecraft:player_attack by @s",
];
const HELD: &[&str] = &[
    "item replace entity @s armor.feet with air",
    "item replace entity @s weapon.mainhand with stick[enchantments={\"drops:handed\":1}]",
    "summon bat 54.5 -60 54.5 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:empty\",equipment:{mainhand:{id:\"minecraft:feather\"}},drop_chances:{mainhand:2.0f}}",
    "damage @e[type=bat,limit=1] 100 minecraft:player_attack by @s",
];
const JUDGED: &[&str] = &[
    "item replace entity @s weapon.mainhand with stick[enchantments={\"drops:judged\":1}]",
    "summon bat 54.5 -60 54.5 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:empty\",equipment:{mainhand:{id:\"minecraft:paper\"}},drop_chances:{mainhand:0.001f}}",
    "damage @e[type=bat,limit=1] 100 minecraft:player_attack by @s",
];
const UNJUDGED: &[&str] = &[
    "summon bat 54.5 -60 54.5 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:empty\",equipment:{mainhand:{id:\"minecraft:flint\"}},drop_chances:{mainhand:0.001f}}",
    "damage @e[type=bat,limit=1] 100 minecraft:magic by @s",
];
const SPARED: &[&str] = &[
    "item replace entity @s weapon.mainhand with stick[enchantments={\"drops:spared\":1}]",
    "summon bat 54.5 -60 54.5 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:empty\",equipment:{mainhand:{id:\"minecraft:string\"}},drop_chances:{mainhand:2.0f}}",
    "damage @e[type=bat,limit=1] 100 minecraft:player_attack by @s",
];
const CHECKS: &[&str] = &[
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:paper\"}}]",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:flint\"}}]",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:string\"}}]",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:stick\"}}]",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:blaze_rod\"}}]",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:bone\"}}]",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:feather\"}}]",
    "kill @e[type=item]",
    "item replace entity @s weapon.mainhand with air",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, kill_wearing)],
    )
}

fn kill_wearing(session: &mut Session) {
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    for (wearing, what) in [
        (HELMET, "a helmet's enchantment"),
        (CHESTPLATE, "a victim-side enchantment"),
        (BOOTS, "an enchantment out of its slot"),
        (HELD, "the same in its slot"),
        (JUDGED, "an effect list behind a loot condition"),
        (UNJUDGED, "the same with another damage type"),
        (SPARED, "a condition on the victim, which reads the killer"),
    ] {
        run(session, wearing);
        session.listen(&format!("the bat dies under {what}"), SETTLING);
    }
    run(session, CHECKS);
}
