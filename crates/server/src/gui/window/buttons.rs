use eframe::egui::{
    self, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    TextStyle, TextWrapMode, Vec2, WidgetText, pos2,
};

use super::theme::Theme;
use crate::gui::settings::IconShape;

pub fn icon_button(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: &[IconShape],
    label: &str,
    colour: Option<Color32>,
) -> Response {
    let mut text = egui::RichText::new(label);
    if let Some(colour) = colour {
        text = text.color(colour);
    }
    let galley = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Button,
    );
    let padding = ui.spacing().button_padding;
    let gap = ui.spacing().icon_spacing;
    let side = theme.layout.icon_size;
    let width = padding.x * 2.0 + side + gap + galley.size().x;
    let height = (padding.y * 2.0 + galley.size().y.max(side)).max(ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        let painter = ui.painter();
        painter.rect_filled(
            rect.expand(visuals.expansion),
            visuals.corner_radius,
            visuals.weak_bg_fill,
        );
        let ink = colour.unwrap_or_else(|| visuals.text_color());
        let icon_rect = Rect::from_min_size(
            pos2(rect.left() + padding.x, rect.center().y - side / 2.0),
            Vec2::splat(side),
        );
        paint(painter, theme, icon, icon_rect, ink);
        painter.galley(
            pos2(
                icon_rect.right() + gap,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            ink,
        );
    }
    response
}

pub fn confirm_button(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: &[IconShape],
    label: &str,
    confirm_label: &str,
    salt: &str,
    confirm: bool,
) -> bool {
    let id = ui.make_persistent_id((label, salt));
    let armed = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let response = if armed {
        icon_button(ui, theme, icon, confirm_label, Some(theme.error))
    } else {
        icon_button(ui, theme, icon, label, None)
    };
    if response.clicked() {
        if !confirm || armed {
            ui.data_mut(|data| data.remove::<bool>(id));
            return true;
        }
        ui.data_mut(|data| data.insert_temp(id, true));
    } else if armed && !response.hovered() {
        ui.data_mut(|data| data.remove::<bool>(id));
    }
    false
}

fn paint(painter: &Painter, theme: &Theme, icon: &[IconShape], rect: Rect, colour: Color32) {
    let scale = rect.width() / theme.icons.grid;
    let at = |[x, y]: [f32; 2]| -> Pos2 { rect.min + Vec2::new(x, y) * scale };
    let outline =
        |width: Option<f32>| Stroke::new(width.unwrap_or(theme.icons.stroke) * scale, colour);
    for shape in icon {
        match shape {
            IconShape::Line {
                points,
                closed,
                width,
            } => {
                let path: Vec<Pos2> = points.iter().copied().map(at).collect();
                if *closed {
                    painter.add(Shape::closed_line(path, outline(*width)));
                } else {
                    painter.line(path, outline(*width));
                }
            }
            IconShape::Circle {
                center,
                radius,
                fill,
            } => {
                if *fill {
                    painter.circle_filled(at(*center), radius * scale, colour);
                } else {
                    painter.circle_stroke(at(*center), radius * scale, outline(None));
                }
            }
            IconShape::Rect {
                rect: [x, y, width, height],
                corner,
                fill,
            } => {
                let shape_rect =
                    Rect::from_min_size(at([*x, *y]), Vec2::new(*width, *height) * scale);
                let radius = CornerRadius::same((corner * scale).round() as u8);
                if *fill {
                    painter.rect_filled(shape_rect, radius, colour);
                } else {
                    painter.rect_stroke(shape_rect, radius, outline(None), StrokeKind::Middle);
                }
            }
        }
    }
}
