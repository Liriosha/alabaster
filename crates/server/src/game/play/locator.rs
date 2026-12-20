use calcite_nbt::{Compound, Tag};

use super::PlayListener;

const ICON: &str = "locator_bar_icon";
const STYLE: &str = "style";
const COLOR: &str = "color";
const NAMESPACE: &str = "minecraft:";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocatorIcon {
    pub style: Option<String>,
    pub color: Option<i32>,
}

pub fn read_locator_icon(kept: &Compound, default_style: &str) -> LocatorIcon {
    let Some(saved) = kept.compound(ICON) else {
        return LocatorIcon::default();
    };
    let style = saved.string(STYLE).map(|style| {
        if style.contains(':') {
            style.to_owned()
        } else {
            format!("{NAMESPACE}{style}")
        }
    });
    LocatorIcon {
        style: style.filter(|style| style != default_style),
        color: saved.int(COLOR),
    }
}

pub fn write_locator_icon(kept: &mut Compound, icon: &LocatorIcon, default_style: &str) {
    if icon.style.is_none() && icon.color.is_none() {
        kept.remove(ICON);
        return;
    }
    let mut saved = Compound::new();
    let style = icon.style.as_deref().unwrap_or(default_style);
    saved.insert(STYLE.to_owned(), Tag::String(style.to_owned()));
    if let Some(color) = icon.color {
        saved.insert(COLOR.to_owned(), Tag::Int(color));
    }
    kept.insert(ICON.to_owned(), Tag::Compound(saved.into_java_order()));
}

impl PlayListener {
    pub fn locator_icon(&self, default_style: &str) -> LocatorIcon {
        read_locator_icon(self.carried.kept(), default_style)
    }

    pub fn set_locator_icon(&mut self, icon: &LocatorIcon, default_style: &str) {
        write_locator_icon(self.carried.kept_mut(), icon, default_style);
    }
}
