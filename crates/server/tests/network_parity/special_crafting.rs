use std::net::SocketAddr;

use calcite_protocol::play::ClickInput;

use super::clicks::{click, clicks};
use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAR: &str =
    r#"firework_star[firework_explosion={shape:"star",colors:[255,65280],has_trail:true}]"#;
const BOOK: &str =
    r#"written_book[written_book_content={title:"Tale",author:"Me",pages:["one","two"]}]"#;
const COPIED_BOOK: &str =
    r#"written_book[written_book_content={title:"Tale",author:"Me",generation:2,pages:["one"]}]"#;

struct Recipe {
    name: &'static str,
    grid: &'static [&'static str],
}

const RECIPES: &[Recipe] = &[
    Recipe {
        name: "rocket",
        grid: &["paper", "gunpowder", STAR],
    },
    Recipe {
        name: "long rocket",
        grid: &["gunpowder", "paper", "gunpowder", "gunpowder"],
    },
    Recipe {
        name: "rocket with too much fuel",
        grid: &["gunpowder", "gunpowder", "gunpowder", "gunpowder"],
    },
    Recipe {
        name: "star",
        grid: &["gunpowder", "red_dye", "gold_nugget", "diamond"],
    },
    Recipe {
        name: "twinkling star",
        grid: &["glowstone_dust", "gunpowder", "lime_dye", "blue_dye"],
    },
    Recipe {
        name: "star without dye",
        grid: &["gunpowder", "feather"],
    },
    Recipe {
        name: "faded star",
        grid: &[STAR, "white_dye", "black_dye"],
    },
    Recipe {
        name: "book copies",
        grid: &[BOOK, "writable_book", "writable_book"],
    },
    Recipe {
        name: "copy of a copy",
        grid: &[COPIED_BOOK, "writable_book"],
    },
    Recipe {
        name: "decorated shield",
        grid: &[
            "shield",
            "white_banner[banner_patterns=[{pattern:\"minecraft:creeper\",color:\"red\"}]]",
        ],
    },
    Recipe {
        name: "plain banner on a shield",
        grid: &["red_banner", "shield"],
    },
    Recipe {
        name: "banner copy",
        grid: &[
            "red_banner",
            "red_banner[banner_patterns=[{pattern:\"minecraft:stripe_top\",color:\"blue\"}]]",
        ],
    },
    Recipe {
        name: "banner copy of another color",
        grid: &[
            "blue_banner",
            "red_banner[banner_patterns=[{pattern:\"minecraft:stripe_top\",color:\"blue\"}]]",
        ],
    },
];

fn crafting_special(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for recipe in RECIPES {
        let mut commands = vec!["clear".to_owned()];
        for (slot, item) in recipe.grid.iter().enumerate() {
            commands.push(format!(
                "item replace entity @s player.crafting.{slot} with {item}"
            ));
        }
        let commands: Vec<&str> = commands.iter().map(String::as_str).collect();
        run(session, &commands);
        clicks(
            session,
            &[
                click(recipe.name, 0, 0, ClickInput::Pickup, &[], ""),
                click("put the result away", 9, 0, ClickInput::Pickup, &[], ""),
            ],
        );
    }
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "special crafting",
        &[(OPERATOR, crafting_special)],
    )
}
