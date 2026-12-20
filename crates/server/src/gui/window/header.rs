use eframe::egui::load::SizedTexture;
use eframe::egui::{self, Align, Image, Layout, RichText, Sense, TextureHandle, Vec2};

use super::buttons;
use super::theme::Theme;
use crate::gui::settings::Texts;

const STATUS_DOT: f32 = 4.0;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;

pub enum Action {
    Settings,
    Folder,
    Stop,
}

pub struct State<'a> {
    pub mark: &'a TextureHandle,
    pub address: Option<String>,
    pub closing: bool,
    pub confirm: bool,
}

pub fn show(
    ui: &mut egui::Ui,
    theme: &Theme,
    texts: &Texts,
    state: &State,
    copied: &mut bool,
) -> Option<Action> {
    let (status, colour) = match (&state.address, state.closing) {
        (_, true) => (&texts.stopping, theme.error),
        (Some(_), false) => (&texts.running, theme.accent),
        (None, false) => (&texts.starting, theme.warn),
    };
    let mut action = None;
    ui.horizontal_centered(|ui| {
        let side = theme.layout.header_mark;
        ui.add(Image::new(SizedTexture::new(
            state.mark.id(),
            Vec2::splat(side),
        )));
        ui.label(
            RichText::new(&texts.brand)
                .font(theme.bold(theme.layout.brand_size))
                .color(theme.text),
        );
        ui.add_space(f32::from(theme.layout.gap));
        let (dot, _) = ui.allocate_exact_size(Vec2::splat(STATUS_DOT * 2.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), STATUS_DOT, colour);
        ui.label(RichText::new(status).color(colour));
        if state.address.is_some() && !state.closing {
            ui.label(RichText::new(uptime(texts)).color(theme.dim));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let icons = &theme.icons;
            if !state.closing
                && buttons::confirm_button(
                    ui,
                    theme,
                    &icons.stop,
                    &texts.stop,
                    &texts.confirm,
                    "header",
                    state.confirm,
                )
            {
                action = Some(Action::Stop);
            }
            if buttons::icon_button(ui, theme, &icons.settings, &texts.settings, None).clicked() {
                action = Some(Action::Settings);
            }
            if buttons::icon_button(ui, theme, &icons.folder, &texts.open_folder, None).clicked() {
                action = Some(Action::Folder);
            }
            let Some(address) = &state.address else {
                return;
            };
            ui.add_space(f32::from(theme.layout.gap));
            let label = if *copied { &texts.copied } else { &texts.copy };
            let button = buttons::icon_button(ui, theme, &theme.icons.copy, label, None);
            if button.clicked() {
                ui.ctx().copy_text(address.clone());
                *copied = true;
            } else if !button.hovered() {
                *copied = false;
            }
            ui.label(
                RichText::new(address)
                    .font(theme.bold(theme.layout.text_size))
                    .color(theme.text),
            );
            ui.label(RichText::new(&texts.join).color(theme.dim));
        });
    });
    action
}

fn uptime(texts: &Texts) -> String {
    let minutes = crate::system_info::uptime().as_secs() / SECONDS_PER_MINUTE;
    let (hours, minutes) = (minutes / MINUTES_PER_HOUR, minutes % MINUTES_PER_HOUR);
    let template = if hours > 0 {
        &texts.uptime_hours
    } else {
        &texts.uptime_minutes
    };
    template
        .replace("{hours}", &hours.to_string())
        .replace("{minutes}", &minutes.to_string())
}
