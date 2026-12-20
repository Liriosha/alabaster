use eframe::egui::{self, Align, Layout, RichText, ScrollArea};

use super::buttons;
use super::theme::Theme;
use crate::gui::PlayerEntry;
use crate::gui::settings::{GuiSettings, Preferences};
use crate::messages::{Event, EventSender};

const NAME: &str = "{name}";

#[derive(Default)]
pub struct Players {
    search: String,
    selected: Option<String>,
}

impl Players {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        settings: &GuiSettings,
        preferences: &Preferences,
        entries: &[PlayerEntry],
        events: &EventSender,
    ) {
        let texts = &settings.texts;
        let gap = f32::from(theme.layout.gap);
        if !preferences.player_actions
            || self
                .selected
                .as_ref()
                .is_some_and(|name| entries.iter().all(|entry| &entry.name != name))
        {
            self.selected = None;
        }
        theme.card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());
            ui.horizontal(|ui| {
                ui.label(RichText::new(&texts.players).color(theme.dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(entries.len().to_string())
                            .font(theme.bold(theme.layout.text_size))
                            .color(theme.accent),
                    );
                });
            });
            ui.add_space(gap / 2.0);
            if entries.is_empty() {
                ui.label(RichText::new(&texts.nobody).color(theme.dim));
                return;
            }
            theme.search(
                ui,
                "player search",
                &mut self.search,
                &texts.search_players,
                f32::INFINITY,
            );
            ui.add_space(gap / 2.0);
            let query = self.search.trim().to_lowercase();
            ScrollArea::vertical()
                .id_salt("players")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for entry in entries
                        .iter()
                        .filter(|entry| entry.name.to_lowercase().contains(&query))
                    {
                        self.row(ui, theme, settings, preferences, entry, events);
                    }
                });
        });
    }

    fn row(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        settings: &GuiSettings,
        preferences: &Preferences,
        entry: &PlayerEntry,
        events: &EventSender,
    ) {
        let texts = &settings.texts;
        let selected = self.selected.as_ref() == Some(&entry.name);
        ui.horizontal(|ui| {
            let name = ui.selectable_label(selected, RichText::new(&entry.name).color(theme.text));
            if name.clicked() && preferences.player_actions {
                self.selected = if selected {
                    None
                } else {
                    Some(entry.name.clone())
                };
            }
            if entry.operator {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(&texts.operator)
                            .font(theme.small())
                            .color(theme.accent),
                    );
                });
            }
        });
        if !selected {
            return;
        }
        let commands = &settings.commands;
        let send = |template: &str| {
            let _ = events.send(Event::Console(template.replace(NAME, &entry.name)));
        };
        ui.horizontal_wrapped(|ui| {
            let icons = &theme.icons;
            if buttons::confirm_button(
                ui,
                theme,
                &icons.kick,
                &texts.kick,
                &texts.confirm,
                &entry.name,
                preferences.confirm,
            ) {
                send(&commands.kick);
            }
            if buttons::confirm_button(
                ui,
                theme,
                &icons.ban,
                &texts.ban,
                &texts.confirm,
                &entry.name,
                preferences.confirm,
            ) {
                send(&commands.ban);
            }
            let (icon, label, command) = if entry.operator {
                (&icons.deop, &texts.deop, &commands.deop)
            } else {
                (&icons.op, &texts.op, &commands.op)
            };
            if buttons::icon_button(ui, theme, icon, label, None).clicked() {
                send(command);
            }
            if buttons::icon_button(ui, theme, &icons.copy, &texts.copy_name, None).clicked() {
                ui.ctx().copy_text(entry.name.clone());
            }
        });
        ui.add_space(f32::from(theme.layout.gap) / 2.0);
    }
}
