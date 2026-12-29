use calcite_nbt::Tag;

use super::super::Game;
use super::super::chat::{
    CHAT_FILTERED_FULL, ChatTypeBinding, EMOTE_COMMAND, MSG_COMMAND_INCOMING, MSG_COMMAND_OUTGOING,
    PlayerChatMessage, SAY_COMMAND, TEAM_MSG_COMMAND_INCOMING, TEAM_MSG_COMMAND_OUTGOING,
};
use super::super::component::{ClickEvent, Component, Contents, HoverEvent, Style, encode};
use super::super::text::Text;
use super::arguments::entity;
use super::message::{CommandError, failure};
use super::source::CommandSource;
use super::{Ctx, Executor, Target, View};
use crate::messages::ConnectionId;

const TEAM_HOVER: &str = "chat.type.team.hover";
const TEAM_SUGGESTION: &str = "/teammsg ";

pub enum Delivery {
    Broadcast(&'static str),
    Whisper(Vec<ConnectionId>),
    Team {
        shown: Tag,
        receivers: Vec<ConnectionId>,
        sender: Target,
    },
}

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("say message", say),
    ("me action", emote),
    ("msg targets message", whisper),
    ("teammsg message", team_message),
];

fn say(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    game.resolve_chat_message(context, "message", Delivery::Broadcast(SAY_COMMAND))?;
    Ok(1)
}

fn emote(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    game.resolve_chat_message(context, "action", Delivery::Broadcast(EMOTE_COMMAND))?;
    Ok(1)
}

fn whisper(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let targets = game.get_players(entity(context, "targets"), &context.source)?;
    let count = i32::try_from(targets.len()).unwrap_or(i32::MAX);
    game.resolve_chat_message(context, "message", Delivery::Whisper(targets))?;
    Ok(count)
}

fn team_message(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let source = &context.source;
    let sender = game.entity_or_error(source)?;
    let holder = game
        .view(sender)
        .map(View::scoreboard_name)
        .unwrap_or_default();
    let Some(team) = game.scoreboard.team_of(&holder) else {
        return Err(failure("commands.teammsg.failed.noteam", Vec::new()));
    };
    let team_name = team.name.clone();
    let style = Style {
        hover_event: Some(Box::new(HoverEvent::Text(Component::from(
            Contents::Translatable {
                key: TEAM_HOVER.to_owned(),
                fallback: None,
                args: Vec::new(),
            },
        )))),
        click_event: Some(ClickEvent::SuggestCommand(TEAM_SUGGESTION.to_owned())),
        ..Style::default()
    };
    let shown = encode(&team.formatted_display_name().with_style(&style));
    let receivers: Vec<_> = game
        .joined
        .iter()
        .copied()
        .filter(|&other| {
            Target::Player(other) == sender
                || game
                    .player(other)
                    .and_then(|player| game.scoreboard.team_of(&player.profile.name))
                    .is_some_and(|team| team.name == team_name)
        })
        .collect();
    if receivers.is_empty() {
        return Ok(0);
    }
    let count = i32::try_from(receivers.len()).unwrap_or(i32::MAX);
    game.resolve_chat_message(
        context,
        "message",
        Delivery::Team {
            shown,
            receivers,
            sender,
        },
    )?;
    Ok(count)
}

impl Game {
    pub(in crate::game) fn deliver_chat(
        &mut self,
        source: &CommandSource,
        message: &PlayerChatMessage,
        delivery: &Delivery,
    ) {
        let sender = self.source_player(source);
        let name = self.source_display_name(source);
        let mut fully_filtered = false;
        match delivery {
            Delivery::Broadcast(chat_type) => {
                self.broadcast_chat_message(
                    message,
                    &ChatTypeBinding::bind(chat_type, name),
                    sender,
                );
                return;
            }
            Delivery::Whisper(targets) => {
                let incoming = ChatTypeBinding::bind(MSG_COMMAND_INCOMING, name.clone());
                for &target in targets {
                    let Some(target_name) = self
                        .player(target)
                        .map(|player| player.display_name(&self.scoreboard))
                    else {
                        continue;
                    };
                    let outgoing = ChatTypeBinding::bind(MSG_COMMAND_OUTGOING, name.clone())
                        .with_target(target_name);
                    self.send_source_chat(source, message, &outgoing);
                    fully_filtered |= self.send_filtered_chat(sender, target, message, &incoming);
                }
            }
            Delivery::Team {
                shown,
                receivers,
                sender: speaker,
            } => {
                let incoming = ChatTypeBinding::bind(TEAM_MSG_COMMAND_INCOMING, name.clone())
                    .with_target(shown.clone());
                let outgoing = ChatTypeBinding::bind(TEAM_MSG_COMMAND_OUTGOING, name)
                    .with_target(shown.clone());
                for &receiver in receivers {
                    let binding = if Target::Player(receiver) == *speaker {
                        &outgoing
                    } else {
                        &incoming
                    };
                    fully_filtered |= self.send_filtered_chat(sender, receiver, message, binding);
                }
            }
        }
        if fully_filtered && !source.silent {
            let notice = Text::translatable(CHAT_FILTERED_FULL, Vec::new()).into_tag();
            match sender {
                Some(id) => self.tell_player(id, &notice),
                None => self.tell(source.origin, &notice),
            }
        }
    }

    fn send_filtered_chat(
        &mut self,
        sender: Option<ConnectionId>,
        receiver: ConnectionId,
        message: &PlayerChatMessage,
        binding: &ChatTypeBinding,
    ) -> bool {
        let filtered = self.should_filter_message_to(sender, receiver);
        self.send_chat_message(receiver, message, binding, filtered);
        filtered && message.filter_mask.is_fully_filtered()
    }
}
