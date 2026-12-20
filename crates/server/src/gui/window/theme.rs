use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    RichText, Stroke, TextStyle,
};

use crate::gui::settings::{Colours, GuiSettings, Icons, Layout};

const TEXT_FONT: &str = "text";
const BOLD_FONT: &str = "bold";
const LOG_FONT: &str = "log";
const SELECTION_STRENGTH: f32 = 0.45;
const HOVER_STRENGTH: f32 = 1.4;

pub struct Theme {
    pub ground: Color32,
    pub card: Color32,
    pub border: Color32,
    pub well: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub warn: Color32,
    pub error: Color32,
    pub layout: Layout,
    pub icons: Icons,
}

impl Theme {
    pub fn new(colours: &Colours, layout: &Layout, icons: &Icons) -> Theme {
        Theme {
            ground: rgb(colours.ground),
            card: rgb(colours.card),
            border: rgb(colours.border),
            well: rgb(colours.well),
            text: rgb(colours.text),
            dim: rgb(colours.dim),
            accent: rgb(colours.accent),
            warn: rgb(colours.warn),
            error: rgb(colours.error),
            layout: layout.clone(),
            icons: icons.clone(),
        }
    }

    pub fn card(&self) -> Frame {
        Frame::NONE
            .fill(self.card)
            .corner_radius(CornerRadius::same(self.layout.corner))
            .inner_margin(Margin::same(self.layout.padding))
    }

    pub fn well(&self) -> Frame {
        Frame::NONE
            .fill(self.well)
            .corner_radius(CornerRadius::same(self.layout.corner / 2))
            .inner_margin(Margin::same(self.layout.padding / 2))
    }

    pub fn bold(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name(BOLD_FONT.into()))
    }

    pub fn small(&self) -> FontId {
        FontId::proportional(self.layout.small_size)
    }

    pub fn search(&self, ui: &mut egui::Ui, salt: &str, text: &mut String, hint: &str, width: f32) {
        self.well().show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .id(ui.make_persistent_id(salt))
                    .frame(Frame::NONE)
                    .hint_text(RichText::new(hint).color(self.dim))
                    .desired_width(width),
            );
        });
    }

    pub fn install(&self, context: &egui::Context, settings: &GuiSettings) {
        install_fonts(context, settings);
        let layout = &self.layout;
        context.all_styles_mut(|style| {
            style
                .text_styles
                .insert(TextStyle::Body, FontId::proportional(layout.text_size));
            style
                .text_styles
                .insert(TextStyle::Button, FontId::proportional(layout.text_size));
            style
                .text_styles
                .insert(TextStyle::Small, FontId::proportional(layout.small_size));
            style
                .text_styles
                .insert(TextStyle::Monospace, FontId::monospace(layout.log_size));
            style
                .text_styles
                .insert(TextStyle::Heading, self.bold(layout.brand_size));
            let visuals = &mut style.visuals;
            visuals.dark_mode = true;
            visuals.panel_fill = self.ground;
            visuals.window_fill = self.card;
            visuals.extreme_bg_color = self.well;
            visuals.text_edit_bg_color = Some(self.well);
            visuals.hyperlink_color = self.accent;
            visuals.warn_fg_color = self.warn;
            visuals.error_fg_color = self.error;
            visuals.selection.bg_fill = self.accent.gamma_multiply(SELECTION_STRENGTH);
            visuals.selection.stroke = Stroke::new(1.0, self.accent);
            visuals.text_cursor.stroke = Stroke::new(1.0, self.accent);
            let radius = CornerRadius::same(layout.corner / 2);
            let widgets = &mut visuals.widgets;
            for (state, fill) in [
                (&mut widgets.noninteractive, self.card),
                (&mut widgets.inactive, self.border),
                (
                    &mut widgets.hovered,
                    self.border.gamma_multiply(HOVER_STRENGTH),
                ),
                (
                    &mut widgets.active,
                    self.border.gamma_multiply(HOVER_STRENGTH * HOVER_STRENGTH),
                ),
            ] {
                state.bg_fill = fill;
                state.weak_bg_fill = fill;
                state.bg_stroke = Stroke::NONE;
                state.fg_stroke = Stroke::new(1.0, self.text);
                state.corner_radius = radius;
            }
        });
    }
}

fn install_fonts(context: &egui::Context, settings: &GuiSettings) {
    let fonts = &settings.fonts;
    let loaded = [
        (TEXT_FONT, first_readable(&fonts.text)),
        (BOLD_FONT, first_readable(&fonts.bold)),
        (LOG_FONT, first_readable(&fonts.log)),
    ];
    let found: Vec<&str> = loaded
        .iter()
        .filter(|(_, data)| data.is_some())
        .map(|(name, _)| *name)
        .collect();
    if found.is_empty() {
        crate::log::error("Couldn't build server GUI: no font file found");
    }
    let mut definitions = FontDefinitions::default();
    for (name, data) in loaded {
        if let Some(data) = data {
            definitions
                .font_data
                .insert(name.to_owned(), Arc::new(FontData::from_owned(data)));
        }
    }
    let family = |first: &str| -> Vec<String> {
        let mut order: Vec<String> = found
            .iter()
            .filter(|name| **name == first)
            .map(|name| (*name).to_owned())
            .collect();
        order.extend(
            found
                .iter()
                .filter(|name| **name != first)
                .map(|name| (*name).to_owned()),
        );
        order
    };
    definitions
        .families
        .insert(FontFamily::Proportional, family(TEXT_FONT));
    definitions
        .families
        .insert(FontFamily::Monospace, family(LOG_FONT));
    definitions
        .families
        .insert(FontFamily::Name(BOLD_FONT.into()), family(BOLD_FONT));
    context.set_fonts(definitions);
}

fn first_readable(paths: &[String]) -> Option<Vec<u8>> {
    paths.iter().find_map(|path| std::fs::read(path).ok())
}

fn rgb(colour: u32) -> Color32 {
    let [_, red, green, blue] = colour.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}
