use calcite_nbt::Tag;

use super::super::text::compound;
use super::{
    Argument, ClickEvent, Component, Contents, DataSource, HoverEvent, ScoreName, Style, TextColor,
};

const DEFAULT_ATLAS: &str = "minecraft:blocks";

pub fn encode(component: &Component) -> Tag {
    if let Some(text) = component.collapsed() {
        return string(text);
    }
    let mut fields = contents(&component.contents);
    if !component.siblings.is_empty() {
        fields.push((
            "extra",
            Tag::List(component.siblings.iter().map(encode).collect()),
        ));
    }
    style(&component.style, &mut fields);
    compound(fields)
}

pub fn encode_style(style: &Style) -> Tag {
    let mut fields = Vec::new();
    self::style(style, &mut fields);
    compound(fields)
}

fn contents(contents: &Contents) -> Vec<(&'static str, Tag)> {
    match contents {
        Contents::Text(text) => vec![("text", string(text))],
        Contents::Translatable {
            key,
            fallback,
            args,
        } => {
            let mut fields = vec![("translate", string(key))];
            if let Some(fallback) = fallback {
                fields.push(("fallback", string(fallback)));
            }
            if !args.is_empty() {
                fields.push(("with", Tag::List(args.iter().map(argument).collect())));
            }
            fields
        }
        Contents::Keybind(name) => vec![("keybind", string(name))],
        Contents::Score { name, objective } => {
            let name = match name {
                ScoreName::Selector(pattern) => &pattern.source,
                ScoreName::Name(name) => name,
            };
            let score = compound(vec![
                ("name", string(name)),
                ("objective", string(objective)),
            ]);
            vec![("score", score)]
        }
        Contents::Selector { pattern, separator } => {
            let mut fields = vec![("selector", string(&pattern.source))];
            if let Some(separator) = separator {
                fields.push(("separator", encode(separator)));
            }
            fields
        }
        Contents::Nbt {
            path,
            interpret,
            plain,
            separator,
            source,
        } => {
            let mut fields = vec![("nbt", string(path.as_str()))];
            if *interpret {
                fields.push(("interpret", Tag::Byte(1)));
            }
            if *plain {
                fields.push(("plain", Tag::Byte(1)));
            }
            if let Some(separator) = separator {
                fields.push(("separator", encode(separator)));
            }
            fields.push(match source {
                DataSource::Entity(pattern) => ("entity", string(&pattern.source)),
                DataSource::Block(source, _) => ("block", string(source)),
                DataSource::Storage(id) => ("storage", string(id)),
            });
            fields
        }
        Contents::Object {
            atlas,
            sprite,
            fallback,
        } => {
            let mut fields = Vec::new();
            if atlas != DEFAULT_ATLAS {
                fields.push(("atlas", string(atlas)));
            }
            fields.push(("sprite", string(sprite)));
            if let Some(fallback) = fallback {
                fields.push(("fallback", encode(fallback)));
            }
            fields
        }
        Contents::PlayerHead {
            profile,
            hat,
            fallback,
        } => {
            let mut fields = vec![("player", Tag::Compound(profile.clone()))];
            if !hat {
                fields.push(("hat", Tag::Byte(0)));
            }
            if let Some(fallback) = fallback {
                fields.push(("fallback", encode(fallback)));
            }
            fields
        }
    }
}

fn argument(argument: &Argument) -> Tag {
    match argument {
        Argument::Value(value) => value.clone(),
        Argument::Component(component) => encode(component),
    }
}

fn style(style: &Style, fields: &mut Vec<(&'static str, Tag)>) {
    if let Some(color) = style.color {
        fields.push(("color", string(&color_name(color))));
    }
    if let Some(shadow) = style.shadow_color {
        fields.push(("shadow_color", Tag::Int(shadow)));
    }
    let flags = [
        ("bold", style.bold),
        ("italic", style.italic),
        ("underlined", style.underlined),
        ("strikethrough", style.strikethrough),
        ("obfuscated", style.obfuscated),
    ];
    for (name, flag) in flags {
        if let Some(flag) = flag {
            fields.push((name, Tag::Byte(i8::from(flag))));
        }
    }
    if let Some(event) = &style.click_event {
        fields.push(("click_event", click_event(event)));
    }
    if let Some(event) = &style.hover_event {
        fields.push(("hover_event", hover_event(event)));
    }
    if let Some(insertion) = &style.insertion {
        fields.push(("insertion", string(insertion)));
    }
    if let Some(font) = &style.font {
        fields.push(("font", string(font)));
    }
}

pub fn color_name(color: TextColor) -> String {
    match color {
        TextColor::Named(name) => name.to_owned(),
        TextColor::Rgb(value) => format!("#{value:06X}"),
    }
}

fn click_event(event: &ClickEvent) -> Tag {
    let (action, mut fields) = match event {
        ClickEvent::OpenUrl(url) => ("open_url", vec![("url", string(url))]),
        ClickEvent::RunCommand(command) => ("run_command", vec![("command", string(command))]),
        ClickEvent::SuggestCommand(command) => {
            ("suggest_command", vec![("command", string(command))])
        }
        ClickEvent::ChangePage(page) => ("change_page", vec![("page", Tag::Int(*page))]),
        ClickEvent::CopyToClipboard(value) => ("copy_to_clipboard", vec![("value", string(value))]),
        ClickEvent::Custom { id, payload } => {
            let mut fields = vec![("id", string(id))];
            if let Some(payload) = payload {
                fields.push(("payload", payload.clone()));
            }
            ("custom", fields)
        }
        ClickEvent::ShowDialog(dialog) => ("show_dialog", vec![("dialog", dialog.clone())]),
    };
    fields.push(("action", string(action)));
    compound(fields)
}

fn hover_event(event: &HoverEvent) -> Tag {
    let (action, mut fields) = match event {
        HoverEvent::Text(text) => ("show_text", vec![("value", encode(text))]),
        HoverEvent::Item(stack) => {
            let Tag::Compound(mut item) = stack.encode_template() else {
                unreachable!("an item template encodes to a compound");
            };
            item.insert("action".to_owned(), string("show_item"));
            return Tag::Compound(item);
        }
        HoverEvent::Entity { id, uuid, name } => {
            let mut fields = vec![("id", string(id)), ("uuid", Tag::from_uuid(*uuid))];
            if let Some(name) = name {
                fields.push(("name", encode(name)));
            }
            ("show_entity", fields)
        }
    };
    fields.push(("action", string(action)));
    compound(fields)
}

fn string(text: &str) -> Tag {
    Tag::String(text.to_owned())
}
