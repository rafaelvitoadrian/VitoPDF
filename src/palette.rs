use eframe::egui;

#[derive(Default)]
pub struct Palette {
    open: bool,
    query: String,
}

impl Palette {
    pub fn show(&mut self, ctx: &egui::Context, labels: &[&str]) -> Option<usize> {
        let focus = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K));
        if focus {
            self.open = true;
            self.query.clear();
        }
        if !self.open {
            return None;
        }
        let mut picked = None;
        let popup = egui::Modal::new(egui::Id::new("commands")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 54.).min(430.));
            ui.heading("Cari perintah");
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(f32::INFINITY)
                    .hint_text("Ketik nama alat"),
            );
            if focus {
                field.request_focus();
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let query = self.query.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .max_height((ctx.screen_rect().height() * 0.55).min(380.))
                .show(ui, |ui| {
                    let mut first = true;
                    for (i, label) in labels.iter().enumerate() {
                        if !label.to_lowercase().contains(&query) {
                            continue;
                        }
                        let text = egui::RichText::new(*label).color(if first {
                            egui::Color32::WHITE
                        } else {
                            ui.visuals().text_color()
                        });
                        if ui.selectable_label(first, text).clicked() || first && enter {
                            picked = Some(i);
                        }
                        first = false;
                    }
                    if first {
                        ui.label("Tidak ada perintah yang cocok.");
                    }
                });
        });
        if picked.is_some() || popup.should_close() {
            self.open = false;
        }
        picked
    }
}
