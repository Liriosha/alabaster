use calcite_nbt::{Compound, Tag};

use crate::fix::FixFn;
use crate::gson::{lenient_to_nbt, stable_string};
use crate::layout::Ty;
use crate::read::reread;
use crate::tag::{
    boolean, compound, get, is_number, number_int, remove, rename_field, set, string, text,
};

const HOVER_ACTIONS: [&str; 3] = ["show_text", "show_item", "show_entity"];

pub fn register(out: &mut Vec<(u32, FixFn)>) {
    out.push((42900, |cx| {
        let output = cx.output();
        cx.each(Ty::TextComponent, |component| {
            if let Tag::String(json) = component
                && let Some(unflattened) = lenient_to_nbt(json)
            {
                *component = unflattened;
                reread(output, Ty::TextComponent, component);
            }
        });
    }));
    out.push((42910, |cx| {
        let input = cx.input();
        cx.each(Ty::TextComponent, |component| {
            if legacy_hover_event(component) {
                reread(input, Ty::TextComponent, component);
            }
        });
    }));
    out.push((42910, |cx| cx.each(Ty::TextComponent, stringified_flags)));
    out.push((42920, |cx| {
        let output = cx.output();
        cx.each(Ty::TextComponent, |component| {
            let typed_hover =
                get(component, "hoverEvent").is_some_and(|hover| hover_action(hover).is_some());
            if !matches!(component, Tag::Compound(_))
                || (!typed_hover && get(component, "clickEvent").is_none())
            {
                return;
            }
            if let Some(hover) = remove(component, "hoverEvent") {
                set(component, "hover_event", hover_event(hover));
            }
            if let Some(click) = remove(component, "clickEvent")
                && let Some(click) = click_event(click)
            {
                set(component, "click_event", click);
            }
            reread(output, Ty::TextComponent, component);
        });
    }));
}

fn hover_action(hover: &Tag) -> Option<&str> {
    text(get(hover, "action")).filter(|action| HOVER_ACTIONS.contains(action))
}

fn legacy_hover_event(component: &mut Tag) -> bool {
    let Some(hover) = get(component, "hoverEvent") else {
        return false;
    };
    if get(hover, "value").is_none() {
        return false;
    }
    let new = if hover_action(hover) == Some("show_text") {
        let mut hover = hover.clone();
        rename_field(&mut hover, "value", "contents");
        hover
    } else {
        let placeholder = format!("Legacy hoverEvent: {}", stable_string(hover));
        compound([
            ("action", string("show_text")),
            ("contents", compound([("text", Tag::String(placeholder))])),
        ])
    };
    set(component, "hoverEvent", new);
    true
}

fn stringified_flags(component: &mut Tag) {
    let Tag::Compound(fields) = component else {
        return;
    };
    for flag in [
        "bold",
        "italic",
        "underlined",
        "strikethrough",
        "obfuscated",
    ] {
        if let Some(value) = fields.get_mut(flag)
            && let Tag::String(raw) = value
        {
            *value = boolean(raw.eq_ignore_ascii_case("true"));
        }
    }
}

fn hover_event(mut hover: Tag) -> Tag {
    let fields: &[&str] = match text(get(&hover, "action")).unwrap_or("") {
        "show_text" => {
            rename_field(&mut hover, "contents", "value");
            return hover;
        }
        "show_item" => &["id", "count", "components"],
        "show_entity" => &["id", "type", "name"],
        _ => return hover,
    };
    let contents = remove(&mut hover, "contents").unwrap_or_else(|| Tag::Compound(Compound::new()));
    for field in fields {
        if let Some(value) = get(&contents, field) {
            set(&mut hover, field, value.clone());
        }
    }
    if fields.contains(&"type") {
        rename_field(&mut hover, "id", "uuid");
        rename_field(&mut hover, "type", "id");
    }
    hover
}

fn click_event(mut click: Tag) -> Option<Tag> {
    let value = text(get(&click, "value")).unwrap_or("").to_owned();
    match text(get(&click, "action")).unwrap_or("") {
        "open_url" => {
            let web = calcite_java::uri::scheme(&value)
                .ok()
                .flatten()
                .is_some_and(|scheme| matches!(scheme.to_lowercase().as_str(), "http" | "https"));
            if !web {
                return None;
            }
            rename_field(&mut click, "value", "url");
        }
        "open_file" => rename_field(&mut click, "value", "path"),
        "run_command" | "suggest_command" => {
            if value
                .encode_utf16()
                .any(|unit| unit == 167 || unit < 32 || unit == 127)
            {
                return None;
            }
            rename_field(&mut click, "value", "command");
        }
        "change_page" => {
            let old = get(&click, "value")?;
            let page = if is_number(old) {
                number_int(Some(old), 0)
            } else {
                calcite_java::parse_decimal_int(text(Some(old)).unwrap_or(""))?
            };
            remove(&mut click, "value");
            set(&mut click, "page", Tag::Int(page.max(1)));
        }
        _ => {}
    }
    Some(click)
}
