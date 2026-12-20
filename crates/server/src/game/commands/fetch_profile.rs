use calcite_nbt::{Compound, Tag};

use super::super::Game;
use super::super::component::{
    Argument, ClickEvent, Component, Contents, Style, TextColor, encode,
};
use super::super::entities::mob;
use super::super::profile_resolver::Lookup;
use super::Target;
use super::arguments::{entity, string, uuid};
use super::message::{CommandError, failure};
use super::source::CommandSource;
use super::target::View;
use super::{Ctx, Executor};
use crate::messages::Profile;

const ENTITY: &str = "entity";
const NAME: &str = "name";
const ID: &str = "id";
const GREEN: &str = "green";
const WHITE: &str = "white";

pub const EXECUTORS: &[(&str, Executor)] = &[
    ("fetchprofile entity entity", for_entity),
    ("fetchprofile name name", by_name),
    ("fetchprofile id id", by_id),
];

fn by_name(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let name = string(context, NAME).to_owned();
    game.fetch_profile(context.source.clone(), Lookup::Name(name));
    Ok(1)
}

fn by_id(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let id = uuid(context, ID);
    game.fetch_profile(context.source.clone(), Lookup::Id(id));
    Ok(1)
}

pub fn fetched_profile_report(key: &str, argument: Component, profile: &Profile) -> Tag {
    report(key, argument, profile_tag(profile))
}

fn for_entity(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let target = game.get_entity(entity(context, ENTITY), &context.source)?;
    if !game.print_for_avatar(&context.source, target) {
        let name = game
            .view(target)
            .map_or_else(Component::empty, |view| view.display_component(game));
        return Err(failure(
            "commands.fetchprofile.no_profile",
            vec![encode(&name)],
        ));
    }
    Ok(1)
}

impl Game {
    pub(in crate::game) fn print_for_avatar(&self, source: &CommandSource, target: Target) -> bool {
        let Some(profile) = self.view(target).and_then(avatar_profile) else {
            return false;
        };
        let name = self
            .view(target)
            .map_or_else(Component::empty, |view| view.display_component(self));
        let message = report("commands.fetchprofile.entity.success", name, profile);
        self.send_success(source, || message, false);
        true
    }
}

fn avatar_profile(view: View) -> Option<Compound> {
    match view {
        View::Player(player) => Some(profile_tag(&player.profile)),
        View::Entity(_, entity) => match mob::mannequin(entity)?.saved_profile() {
            Tag::Compound(profile) => Some(profile.into_java_order()),
            _ => None,
        },
    }
}

fn report(key: &str, argument: Component, profile: Compound) -> Tag {
    let encoded = Tag::Compound(profile.clone()).to_string();
    let head = Component::from(Contents::PlayerHead {
        profile,
        hat: true,
        fallback: None,
    });
    let head_text = encode(&head).to_string();
    let actions = [
        action(
            translatable("commands.fetchprofile.copy_component", Vec::new()),
            ClickEvent::CopyToClipboard(encoded.clone()),
        ),
        action(
            translatable("commands.fetchprofile.give_item", Vec::new()),
            ClickEvent::RunCommand(format!("give @s minecraft:player_head[profile={encoded}]")),
        ),
        action(
            translatable("commands.fetchprofile.summon_mannequin", Vec::new()),
            ClickEvent::RunCommand(format!(
                "summon minecraft:mannequin ~ ~ ~ {{profile:{encoded}}}"
            )),
        ),
        action(
            translatable(
                "commands.fetchprofile.copy_text",
                vec![colored(head, WHITE)],
            ),
            ClickEvent::CopyToClipboard(head_text),
        ),
    ];
    let mut clickable = Component::empty();
    for (index, button) in actions.into_iter().enumerate() {
        if index > 0 {
            clickable.siblings.push(Component::literal(" ".to_owned()));
        }
        let bracketed = translatable("chat.square_brackets", vec![colored(button, GREEN)]);
        clickable.siblings.push(bracketed);
    }
    encode(&translatable(key, vec![argument, clickable]))
}

pub(in crate::game) fn profile_tag(profile: &Profile) -> Compound {
    let mut tag = Compound::new();
    tag.insert("id".to_owned(), Tag::from_uuid(profile.id));
    tag.insert("name".to_owned(), Tag::String(profile.name.clone()));
    if !profile.properties.is_empty() {
        let properties = profile.properties.iter().map(|property| {
            let mut entry = Compound::new();
            entry.insert("name".to_owned(), Tag::String(property.name.clone()));
            entry.insert("value".to_owned(), Tag::String(property.value.clone()));
            if let Some(signature) = &property.signature {
                entry.insert("signature".to_owned(), Tag::String(signature.clone()));
            }
            Tag::Compound(entry.into_java_order())
        });
        tag.insert("properties".to_owned(), Tag::List(properties.collect()));
    }
    tag.into_java_order()
}

fn action(text: Component, click: ClickEvent) -> Component {
    let style = Style {
        click_event: Some(click),
        ..Style::default()
    };
    text.with_style(&style)
}

fn colored(component: Component, color: &'static str) -> Component {
    let style = Style {
        color: Some(TextColor::Named(color)),
        ..Style::default()
    };
    component.with_style(&style)
}

fn translatable(key: &str, args: Vec<Component>) -> Component {
    Component::from(Contents::Translatable {
        key: key.to_owned(),
        fallback: None,
        args: args
            .into_iter()
            .map(|arg| Argument::Component(Box::new(arg)))
            .collect(),
    })
}
