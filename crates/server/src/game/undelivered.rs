use calcite_nbt::Tag;
use calcite_protocol::{EncodeError, fits_any_frame, plain_text, play};

use super::text::Text;
use crate::messages::{Command, Fallback};

const TRUNCATED_LENGTH: usize = 256;
pub const SYSTEM_CHAT: &str = "clientbound/minecraft:system_chat";
const COMBAT_KILL: &str = "clientbound/minecraft:player_combat_kill";

#[derive(Clone)]
struct Delivery {
    packet: Option<Vec<u8>>,
    fallback: Option<Vec<u8>>,
}

impl Delivery {
    fn new(
        packet: Result<Vec<u8>, EncodeError>,
        fallback: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Delivery {
        match packet {
            Ok(packet) if fits_any_frame(packet.len()) => Delivery {
                packet: Some(packet),
                fallback: None,
            },
            Ok(packet) => Delivery {
                packet: Some(packet),
                fallback: fallback(),
            },
            Err(_) => Delivery {
                packet: None,
                fallback: fallback(),
            },
        }
    }

    fn command(&self, name: &'static str, accepts_fallback: bool) -> Command {
        let fallback = self.fallback.clone().filter(|_| accepts_fallback);
        match (&self.packet, fallback) {
            (Some(packet), None) => Command::Send(packet.clone()),
            (Some(packet), Some(fallback)) => Command::SendOr(
                packet.clone(),
                Fallback {
                    name,
                    packet: fallback,
                },
            ),
            (None, fallback) => Command::Skip(name, fallback),
        }
    }
}

#[derive(Clone)]
pub struct SystemChat(Delivery);

impl SystemChat {
    pub fn new(message: &Tag, overlay: bool) -> SystemChat {
        SystemChat(Delivery::new(
            play::checked_system_chat(message, overlay),
            || {
                let contents = Text::literal(&truncated(message))
                    .color("yellow")
                    .into_tag();
                let explanation =
                    Text::translatable("multiplayer.message_not_delivered", vec![contents])
                        .color("red");
                Some(play::system_chat(&explanation.into_tag(), false))
            },
        ))
    }

    pub fn command(&self, accepts_chat: bool) -> Command {
        self.0.command(SYSTEM_CHAT, accepts_chat)
    }
}

pub fn combat_kill(entity_id: i32, message: &Tag, display_name: Tag) -> Command {
    let delivery = Delivery::new(play::player_combat_kill(entity_id, message), || {
        let contents = Text::literal(&truncated(message))
            .color("yellow")
            .into_tag();
        let explanation =
            Text::translatable("death.attack.message_too_long", vec![contents]).into_tag();
        let fake = Text::translatable("death.attack.even_more_magic", vec![display_name])
            .hover_text(explanation)
            .into_tag();
        play::player_combat_kill(entity_id, &fake).ok()
    });
    delivery.command(COMBAT_KILL, true)
}

fn truncated(message: &Tag) -> String {
    let mut length = 0;
    plain_text(message)
        .chars()
        .take_while(|character| {
            length += character.len_utf16();
            length <= TRUNCATED_LENGTH
        })
        .collect()
}
