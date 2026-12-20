use std::collections::VecDeque;

use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    self, Align, Color32, FontId, Frame, Key, Label, Layout, RichText, ScrollArea, TextEdit,
    TextStyle,
};

use super::theme::Theme;
use crate::gui::settings::GuiSettings;
use crate::gui::{Completion, Link};
use crate::messages::{Event, EventSender};

const STAMP_END: &str = "]: ";
const WARN: &str = "WARN";
const ERROR: &str = "ERROR";
const PROMPT: &str = ">";
const SEARCH_WIDTH: f32 = 220.0;
const INPUT_ID: &str = "command";

#[derive(Clone, Copy)]
enum Level {
    Info,
    Warn,
    Error,
}

struct Line {
    stamp: String,
    text: String,
    lower: String,
    level: Level,
}

struct Cycle {
    completion: Completion,
    index: usize,
    applied: String,
}

pub struct Console {
    lines: VecDeque<Line>,
    max_lines: usize,
    search: String,
    input: String,
    requested: String,
    cycle: Option<Cycle>,
    sent: VecDeque<String>,
    max_sent: usize,
    recalled: Option<usize>,
}

impl Console {
    pub fn new(max_lines: usize, max_sent: usize) -> Console {
        Console {
            lines: VecDeque::new(),
            max_lines,
            search: String::new(),
            input: String::new(),
            requested: String::new(),
            cycle: None,
            sent: VecDeque::new(),
            max_sent,
            recalled: None,
        }
    }

    pub fn add(&mut self, chunk: &str) {
        let mut level = Level::Info;
        for (index, part) in chunk.trim_end_matches('\n').split('\n').enumerate() {
            let (stamp, text) = match part
                .find(STAMP_END)
                .filter(|_| index == 0 && part.starts_with('['))
            {
                Some(end) => part.split_at(end + STAMP_END.len()),
                None => ("", part),
            };
            if !stamp.is_empty() {
                level = level_of(stamp);
            }
            if self.lines.len() == self.max_lines {
                self.lines.pop_front();
            }
            self.lines.push_back(Line {
                stamp: stamp.to_owned(),
                text: text.to_owned(),
                lower: part.to_lowercase(),
                level,
            });
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        settings: &GuiSettings,
        link: &Link,
        events: &EventSender,
    ) {
        let texts = &settings.texts;
        let gap = f32::from(theme.layout.gap);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&texts.console).color(theme.dim));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme.search(
                    ui,
                    "log search",
                    &mut self.search,
                    &texts.search_log,
                    SEARCH_WIDTH,
                )
            });
        });
        ui.add_space(gap / 2.0);
        let font = FontId::monospace(theme.layout.log_size);
        let row = ui.text_style_height(&TextStyle::Monospace);
        let completion = self.shown_completion(link);
        let hints = if completion.is_some() {
            row + gap / 2.0
        } else {
            0.0
        };
        let input_height = row + f32::from(theme.layout.padding) + gap + hints;
        let log_height = (ui.available_height() - input_height).max(row);
        let query = self.search.trim().to_lowercase();
        let shown: Vec<&Line> = self
            .lines
            .iter()
            .filter(|line| line.lower.contains(&query))
            .collect();
        theme.well().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(log_height - f32::from(theme.layout.padding));
            ScrollArea::both()
                .id_salt("log")
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show_rows(ui, row, shown.len(), |ui, rows| {
                    for line in &shown[rows] {
                        ui.add(Label::new(job(line, theme, &font)).extend());
                    }
                });
        });
        ui.add_space(gap / 2.0);
        if let Some((completion, selected)) = &completion {
            self.hints(
                ui,
                theme,
                settings.suggestions_shown,
                completion,
                *selected,
                &font,
            );
        }
        ui.add_space(gap / 2.0);
        self.input(ui, theme, &texts.command_hint, font, link, events);
    }

    fn shown_completion(&self, link: &Link) -> Option<(Completion, Option<usize>)> {
        if let Some(cycle) = self
            .cycle
            .as_ref()
            .filter(|cycle| cycle.applied == self.input)
        {
            return Some((cycle.completion.clone(), Some(cycle.index)));
        }
        link.completion_for(&self.input)
            .filter(|completion| !completion.options.is_empty() && !self.input.is_empty())
            .map(|completion| (completion, None))
    }

    fn hints(
        &self,
        ui: &mut egui::Ui,
        theme: &Theme,
        limit: usize,
        completion: &Completion,
        selected: Option<usize>,
        font: &FontId,
    ) {
        let first = selected.map_or(0, |index| (index + 1).saturating_sub(limit));
        ui.horizontal(|ui| {
            for (index, option) in completion
                .options
                .iter()
                .enumerate()
                .skip(first)
                .take(limit)
            {
                let colour = if Some(index) == selected {
                    theme.accent
                } else {
                    theme.dim
                };
                ui.add(
                    Label::new(RichText::new(option).font(font.clone()).color(colour))
                        .selectable(false),
                );
            }
        });
    }

    fn input(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        hint: &str,
        font: FontId,
        link: &Link,
        events: &EventSender,
    ) {
        theme.well().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(PROMPT).font(font.clone()).color(theme.accent));
                let edit = TextEdit::singleline(&mut self.input)
                    .id(ui.make_persistent_id(INPUT_ID))
                    .frame(Frame::NONE)
                    .font(font)
                    .lock_focus(true)
                    .hint_text(RichText::new(hint).color(theme.dim))
                    .desired_width(f32::INFINITY);
                let response = ui.add(edit);
                if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    self.send(events);
                    response.request_focus();
                } else if response.has_focus() {
                    let (up, down, tab) = ui.input(|input| {
                        (
                            input.key_pressed(Key::ArrowUp),
                            input.key_pressed(Key::ArrowDown),
                            input.key_pressed(Key::Tab),
                        )
                    });
                    let moved = if tab {
                        self.complete(link)
                    } else {
                        (up || down) && self.recall(up)
                    };
                    if moved {
                        let mut state =
                            TextEditState::load(ui.ctx(), response.id).unwrap_or_default();
                        state
                            .cursor
                            .set_char_range(Some(CCursorRange::one(CCursor::end_of_str(
                                &self.input,
                            ))));
                        state.store(ui.ctx(), response.id);
                    }
                }
            });
        });
        if self.input != self.requested {
            self.requested = self.input.clone();
            if !self.input.trim().is_empty() {
                let _ = events.send(Event::ConsoleSuggestions(self.input.clone()));
            }
        }
    }

    fn complete(&mut self, link: &Link) -> bool {
        let (completion, index) = match self
            .cycle
            .take()
            .filter(|cycle| cycle.applied == self.input)
        {
            Some(cycle) => {
                let next = (cycle.index + 1) % cycle.completion.options.len();
                (cycle.completion, next)
            }
            None => match link
                .completion_for(&self.input)
                .filter(|completion| !completion.options.is_empty())
            {
                Some(completion) => (completion, 0),
                None => return false,
            },
        };
        let kept = completion
            .command
            .get(..completion.start)
            .unwrap_or(&completion.command);
        self.input = format!("{kept}{}", completion.options[index]);
        self.cycle = Some(Cycle {
            completion,
            index,
            applied: self.input.clone(),
        });
        true
    }

    fn send(&mut self, events: &EventSender) {
        let text = self.input.trim().to_owned();
        self.input.clear();
        self.recalled = None;
        self.cycle = None;
        if text.is_empty() {
            return;
        }
        if self.sent.back() != Some(&text) {
            if self.sent.len() == self.max_sent {
                self.sent.pop_front();
            }
            self.sent.push_back(text.clone());
        }
        let _ = events.send(Event::Console(text));
    }

    fn recall(&mut self, older: bool) -> bool {
        let next = match (self.recalled, older) {
            (None, true) => self.sent.len().checked_sub(1),
            (None, false) => return false,
            (Some(index), true) => Some(index.saturating_sub(1)),
            (Some(index), false) => Some(index + 1).filter(|&next| next < self.sent.len()),
        };
        self.recalled = next;
        self.input = next
            .and_then(|index| self.sent.get(index))
            .cloned()
            .unwrap_or_default();
        true
    }
}

fn level_of(stamp: &str) -> Level {
    let name = stamp
        .trim_end_matches(STAMP_END)
        .rsplit(' ')
        .next()
        .unwrap_or_default();
    match name {
        WARN => Level::Warn,
        ERROR => Level::Error,
        _ => Level::Info,
    }
}

fn job(line: &Line, theme: &Theme, font: &FontId) -> LayoutJob {
    let colour: Color32 = match line.level {
        Level::Info => theme.text,
        Level::Warn => theme.warn,
        Level::Error => theme.error,
    };
    let mut job = LayoutJob::default();
    job.append(
        &line.stamp,
        0.0,
        TextFormat::simple(font.clone(), theme.dim),
    );
    job.append(&line.text, 0.0, TextFormat::simple(font.clone(), colour));
    job
}
