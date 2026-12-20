use crate::outbox::Outbox;
use calcite_advancements::{AdvancementDefinition, AdvancementDisplay};
use calcite_nbt::{Compound, Tag};
use calcite_protocol::plain_text;

use super::super::chat::{compound, display_name, text};
use crate::game::scoreboard::Team;
use crate::game::sounds::PlacedSound;
use crate::log;
use crate::messages::Profile;

const FRAMES: [(&str, &str); 3] = [
    ("task", "green"),
    ("challenge", "dark_purple"),
    ("goal", "green"),
];

pub enum Broadcast {
    Chat(crate::game::SystemChat),
    Sound(PlacedSound),
}

pub struct Announcer<'a> {
    pub player: &'a Profile,
    pub team: Option<&'a Team>,
    pub enabled: bool,
    pub to_self: bool,
    pub to_others: &'a mut Vec<Broadcast>,
}

impl Announcer<'_> {
    pub fn message(&self, display: &AdvancementDisplay) -> Option<Tag> {
        (self.enabled && display.announce_to_chat).then(|| message(display, self.player, self.team))
    }

    pub fn send(&mut self, message: &Tag, commands: &Outbox) {
        let chat = announcement(message);
        if self.to_self {
            let _ = commands.send(chat.command(true));
        }
        self.to_others.push(Broadcast::Chat(chat));
    }
}

fn announcement(message: &Tag) -> crate::game::SystemChat {
    log::info(&format!("System chat: {}", plain_text(message)));
    crate::game::SystemChat::new(message, false)
}

pub fn advancement_name(definition: &AdvancementDefinition) -> Tag {
    match &definition.display {
        Some(display) => decorated_name(display),
        None => text(&definition.name),
    }
}

fn message(display: &AdvancementDisplay, player: &Profile, team: Option<&Team>) -> Tag {
    let frame = FRAMES[usize::from(display.frame)].0;
    compound(vec![
        ("translate", text(&format!("chat.type.advancement.{frame}"))),
        (
            "with",
            Tag::List(vec![display_name(player, team), decorated_name(display)]),
        ),
    ])
}

fn decorated_name(display: &AdvancementDisplay) -> Tag {
    let color = FRAMES[usize::from(display.frame)].1;
    let mut tooltip = copied(&display.title);
    if !tooltip.contains_key("color") {
        tooltip.insert("color".to_owned(), text(color));
    }
    let mut extra = match tooltip.remove("extra") {
        Some(Tag::List(extra)) => extra,
        _ => Vec::new(),
    };
    extra.extend([
        text(
            "
",
        ),
        display.description.clone(),
    ]);
    tooltip.insert("extra".to_owned(), Tag::List(extra));
    let mut title = copied(&display.title);
    title.insert(
        "hover_event".to_owned(),
        compound(vec![
            ("action", text("show_text")),
            ("value", Tag::Compound(tooltip)),
        ]),
    );
    compound(vec![
        ("translate", text("chat.square_brackets")),
        ("with", Tag::List(vec![Tag::Compound(title)])),
        ("color", text(color)),
    ])
}

fn copied(component: &Tag) -> Compound {
    match component {
        Tag::Compound(compound) => compound.clone(),
        other => {
            let mut compound = Compound::new();
            compound.insert("text".to_owned(), other.clone());
            compound
        }
    }
}
