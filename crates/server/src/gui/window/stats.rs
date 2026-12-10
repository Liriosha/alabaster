use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Layout, Mesh, RichText, Sense, Shape, Stroke, Vec2, pos2};

use super::memory;
use super::theme::Theme;
use crate::gui::Link;
use crate::gui::settings::{StatsSettings, Texts};

const NANOS_PER_MILLI: f32 = 1_000_000.0;
const MIB: f32 = 1024.0 * 1024.0;
const MIB_PER_GIB: f32 = 1024.0;
const PERCENT: f32 = 100.0;
const MILLIS_PER_SECOND: f32 = 1000.0;
const FILL_STRENGTH: f32 = 0.28;

pub struct Stats {
    settings: StatsSettings,
    memory: VecDeque<f32>,
    ticks: VecDeque<f32>,
    used_mib: f32,
    total_mib: f32,
    millis: f32,
    next: Instant,
}

struct Metric<'a> {
    title: &'a str,
    value: String,
    detail: String,
    colour: Color32,
    history: &'a VecDeque<f32>,
    floor: f32,
}

impl Stats {
    pub fn new(settings: &StatsSettings) -> Stats {
        let samples = settings.samples;
        Stats {
            settings: settings.clone(),
            memory: VecDeque::with_capacity(samples),
            ticks: VecDeque::with_capacity(samples),
            used_mib: 0.0,
            total_mib: 0.0,
            millis: 0.0,
            next: Instant::now(),
        }
    }

    pub fn sample(&mut self, link: &Link) {
        let now = Instant::now();
        if now < self.next {
            return;
        }
        self.next = now + Duration::from_millis(self.settings.interval_millis);
        let (used, total) = memory::read().map_or((0, 0), |memory| (memory.used, memory.total));
        self.used_mib = used as f32 / MIB;
        self.total_mib = total as f32 / MIB;
        self.millis = link.average_tick_nanos() as f32 / NANOS_PER_MILLI;
        push(&mut self.memory, self.used_mib, self.settings.samples);
        push(&mut self.ticks, self.millis, self.settings.samples);
    }

    pub fn show(&self, ui: &mut egui::Ui, theme: &Theme, texts: &Texts) {
        let gap = f32::from(theme.layout.gap);
        let used = format!("{:.0}", self.used_mib);
        let memory_detail = if self.total_mib > 0.0 {
            let share = format!("{:.0}", self.used_mib / self.total_mib * PERCENT);
            texts
                .memory_detail
                .replace("{share}", &share)
                .replace("{total}", &format!("{:.1}", self.total_mib / MIB_PER_GIB))
        } else {
            String::new()
        };
        let memory = Metric {
            title: &texts.memory,
            value: texts.memory_value.replace("{used}", &used),
            detail: memory_detail,
            colour: theme.accent,
            history: &self.memory,
            floor: self.settings.memory_floor_mb,
        };
        self.metric(ui, theme, &memory);
        ui.add_space(gap);
        let tps = MILLIS_PER_SECOND / self.millis.max(self.settings.budget_millis);
        let tick = Metric {
            title: &texts.tick,
            value: texts
                .tick_value
                .replace("{millis}", &format!("{:.1}", self.millis)),
            detail: texts.tick_detail.replace("{tps}", &format!("{tps:.1}")),
            colour: self.tick_colour(theme),
            history: &self.ticks,
            floor: self.settings.tick_floor_millis,
        };
        self.metric(ui, theme, &tick);
        ui.add_space(gap);
    }

    fn tick_colour(&self, theme: &Theme) -> Color32 {
        if self.millis >= self.settings.budget_millis {
            theme.error
        } else if self.millis >= self.settings.warn_millis {
            theme.warn
        } else {
            theme.accent
        }
    }

    fn metric(&self, ui: &mut egui::Ui, theme: &Theme, metric: &Metric) {
        theme.card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(metric.title).color(theme.dim));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(&metric.detail)
                            .font(theme.small())
                            .color(theme.dim),
                    );
                });
            });
            ui.label(
                RichText::new(&metric.value)
                    .font(theme.bold(theme.layout.value_size))
                    .color(theme.text),
            );
            ui.add_space(f32::from(theme.layout.gap) / 2.0);
            self.graph(ui, theme, metric);
        });
    }

    fn graph(&self, ui: &mut egui::Ui, theme: &Theme, metric: &Metric) {
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), theme.layout.graph_height),
            Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        let top = metric.history.iter().copied().fold(0.0, f32::max) * self.settings.headroom;
        let scale = top.max(metric.floor);
        let step = rect.width() / (self.settings.samples - 1) as f32;
        let skipped = self.settings.samples - metric.history.len();
        let points: Vec<_> = metric
            .history
            .iter()
            .enumerate()
            .map(|(index, &value)| {
                pos2(
                    rect.left() + (skipped + index) as f32 * step,
                    rect.bottom() - (value / scale).min(1.0) * rect.height(),
                )
            })
            .collect();
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, theme.border),
        );
        if points.len() < 2 {
            return;
        }
        let mut mesh = Mesh::default();
        let fill = metric.colour.gamma_multiply(FILL_STRENGTH);
        for (index, point) in points.iter().enumerate() {
            mesh.colored_vertex(*point, fill);
            mesh.colored_vertex(pos2(point.x, rect.bottom()), Color32::TRANSPARENT);
            if index > 0 {
                let base = (index * 2) as u32;
                mesh.add_triangle(base - 2, base - 1, base);
                mesh.add_triangle(base - 1, base + 1, base);
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.line(points, Stroke::new(theme.layout.graph_line, metric.colour));
    }
}

fn push(history: &mut VecDeque<f32>, value: f32, samples: usize) {
    if history.len() == samples {
        history.pop_front();
    }
    history.push_back(value);
}
