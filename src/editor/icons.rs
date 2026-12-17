use super::*;
use egui::{Stroke, StrokeKind};

/// The same action is rendered as a labelled row or a compact rail button.
pub(super) fn action(
    ui: &mut egui::Ui,
    label: &str,
    tab: Inspector,
    selected: bool,
    compact: bool,
) -> bool {
    let p = ThemePalette::from_dark(ui.visuals().dark_mode);
    let width = if compact { 32. } else { ui.available_width() };
    let (r, response) = ui.allocate_exact_size(Vec2::new(width, 32.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            r,
            6,
            if selected {
                p.primary.gamma_multiply(0.14)
            } else {
                p.surface_container
            },
        );
    }
    let c = r.left_center() + Vec2::new(16., 0.);
    let color = if selected {
        p.primary
    } else if compact {
        p.on_surface_variant
    } else {
        match tab {
            Inspector::Forms | Inspector::Sign => crate::app::Tool::Watermark,
            Inspector::Comments => crate::app::Tool::ImagesToPdf,
            Inspector::Bookmarks | Inspector::Protect => crate::app::Tool::PageNumbers,
            Inspector::Pages | Inspector::Ocr => crate::app::Tool::Compress,
            _ => crate::app::Tool::Merge,
        }
        .display_accent(ui.visuals().dark_mode)
    };
    let stroke = Stroke::new(1.6_f32, color);
    let painter = ui.painter();
    let line = |pts: &[(f32, f32)]| {
        for pair in pts.windows(2) {
            let point = |(x, y)| c + Vec2::new(x, y);
            painter.line_segment([point(pair[0]), point(pair[1])], stroke);
        }
    };
    let rect = |x, y, w, h| {
        painter.rect_stroke(
            Rect::from_center_size(c + Vec2::new(x, y), Vec2::new(w, h)),
            2,
            stroke,
            StrokeKind::Middle,
        );
    };
    match tab {
        Inspector::Export => {
            rect(-2., 2., 12., 12.);
            line(&[(-2., 2.), (7., -7.), (1., -7.), (7., -7.), (7., -1.)]);
        }
        Inspector::Redact => {
            rect(0., 0., 16., 12.);
            line(&[(-5., 0.), (5., 0.)]);
        }
        Inspector::Markup => {
            line(&[(-7., 7.), (7., 7.)]);
            line(&[
                (-5., 3.),
                (-4., -1.),
                (3., -8.),
                (7., -4.),
                (0., 3.),
                (-5., 3.),
            ]);
        }
        Inspector::Search => {
            painter.circle_stroke(c - Vec2::splat(2.), 5.5, stroke);
            line(&[(2., 2.), (7., 7.)]);
        }
        Inspector::Bookmarks => line(&[
            (-6., 8.),
            (-6., -8.),
            (6., -8.),
            (6., 8.),
            (0., 4.),
            (-6., 8.),
        ]),
        Inspector::Comments => {
            line(&[
                (-7., 8.),
                (-7., -7.),
                (7., -7.),
                (7., 4.),
                (-3., 4.),
                (-7., 8.),
            ]);
            line(&[(-4., -2.), (4., -2.)]);
        }
        Inspector::Pages => {
            for x in [-4., 4.] {
                for y in [-4., 4.] {
                    rect(x, y, 5., 5.);
                }
            }
        }
        Inspector::Protect => {
            rect(0., 3., 14., 10.);
            line(&[
                (-4., -2.),
                (-4., -6.),
                (-2., -8.),
                (2., -8.),
                (4., -6.),
                (4., -2.),
            ]);
        }
        Inspector::Forms => {
            rect(0., 0., 14., 16.);
            line(&[(-4., 0.), (-1., 3.), (4., -3.)]);
        }
        Inspector::Ocr => {
            rect(0., 0., 16., 14.);
            line(&[(-5., -2.), (5., -2.)]);
            line(&[(-5., 2.), (2., 2.)]);
        }
        Inspector::Text if label == "Tambah teks" => {
            line(&[(-7., -6.), (7., -6.)]);
            line(&[(0., -6.), (0., 7.)]);
            line(&[(-4., 7.), (4., 7.)]);
        }
        Inspector::Text | Inspector::Sign => {
            line(&[
                (-7., 7.),
                (-6., 3.),
                (4., -7.),
                (7., -4.),
                (-3., 6.),
                (-7., 7.),
            ]);
            if tab == Inspector::Sign {
                line(&[(0., 7.), (8., 7.)]);
            }
        }
    }
    if !compact {
        painter.text(
            c + Vec2::new(20., 0.),
            egui::Align2::LEFT_CENTER,
            label,
            egui::TextStyle::Body.resolve(ui.style()),
            if selected { p.primary } else { p.on_surface },
        );
    }
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
