use super::*;
use crate::preview::Raster;
use std::collections::VecDeque;

#[derive(Default, Copy, Clone, PartialEq)]
pub(super) enum Layout {
    #[default]
    Single,
    Continuous,
    Spread,
}

type Key = (usize, bool);
#[derive(Default)]
pub(super) struct Pages {
    cache: VecDeque<(Key, Option<egui::TextureHandle>)>,
    pending: Option<Receiver<Result<Raster, String>>>,
    key: Key,
    pub layout: Layout,
    pub jump: Option<usize>,
    pub thumbs: bool,
}

impl Pages {
    pub fn invalidate(&mut self) {
        self.cache.clear();
        self.pending = None;
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.pending {
            let image = match rx.try_recv() {
                Ok(Ok(raster)) => Some(crate::app::texture_from_raster(ctx, raster)),
                Err(TryRecvError::Empty) => return,
                _ => None,
            };
            self.pending = None;
            self.cache.push_front((self.key, image));
            // Fixed limits per document, independent of PDF length.
            let limit = if self.key.1 { 16 } else { 6 };
            if self.cache.iter().filter(|(k, _)| k.1 == self.key.1).count() > limit
                && let Some(index) = self.cache.iter().rposition(|(k, _)| k.1 == self.key.1)
            {
                self.cache.remove(index);
            }
        }
    }
    fn tile(&mut self, ui: &mut egui::Ui, tx: &Sender<(Command, Inspector)>, key: Key, rect: Rect) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        if let Some(index) = self.cache.iter().position(|(k, _)| *k == key) {
            if let Some(entry) = self.cache.remove(index) {
                if let Some(t) = &entry.1 {
                    let scale =
                        (rect.width() / t.size_vec2().x).min(rect.height() / t.size_vec2().y);
                    ui.painter().image(
                        t.id(),
                        Rect::from_center_size(rect.center(), t.size_vec2() * scale),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Gagal",
                        egui::TextStyle::Small.resolve(ui.style()),
                        ui.visuals().error_fg_color,
                    );
                }
                self.cache.push_front(entry);
            }
        } else {
            ui.painter()
                .rect_filled(rect, 4, ui.visuals().faint_bg_color);
            if self.pending.is_none() {
                let (reply, rx) = mpsc::channel();
                if tx
                    .send((Command::Tile(key.0, key.1, reply), Inspector::Pages))
                    .is_ok()
                {
                    self.pending = Some(rx);
                    self.key = key;
                }
            }
        }
    }
}

impl Editor {
    pub(super) fn thumbnails(&mut self, ui: &mut egui::Ui, editable: bool) {
        let count = self.view.as_ref().map_or(0, |v| v.count);
        ui.weak("Seret untuk mengubah urutan.");
        egui::ScrollArea::vertical()
            .id_salt(("thumbs", self.id))
            .show_rows(ui, 114., count, |ui, range| {
                for row in range {
                    let page = row + 1;
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 114.),
                        egui::Sense::click_and_drag(),
                    );
                    let hover = response.dnd_hover_payload::<usize>().is_some();
                    if page == self.page || hover {
                        let p = ThemePalette::from_dark(ui.visuals().dark_mode);
                        ui.painter().rect_stroke(
                            rect,
                            6,
                            egui::Stroke::new(if hover { 3_f32 } else { 1_f32 }, p.primary),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ui.painter().rect_filled(
                        Rect::from_center_size(rect.center(), Vec2::new(74., 104.)),
                        3,
                        ui.visuals().faint_bg_color,
                    );
                    self.pages.tile(
                        ui,
                        &self.commands,
                        (page, true),
                        rect.shrink2(Vec2::new(12., 6.)),
                    );
                    ui.painter().text(
                        rect.left_center() + Vec2::new(8., 0.),
                        egui::Align2::LEFT_CENTER,
                        page.to_string(),
                        egui::TextStyle::Small.resolve(ui.style()),
                        ui.visuals().text_color(),
                    );
                    if response.clicked() && !self.busy {
                        self.page = page;
                        self.pages.jump = Some(page);
                    }
                    if editable && !self.busy {
                        response.dnd_set_drag_payload(page);
                        if let Some(from) = response.dnd_release_payload::<usize>()
                            && *from != page
                        {
                            self.request(Command::Edit(Change::MoveTo(*from, page)));
                        }
                    }
                }
            });
    }

    pub(super) fn reading(&mut self, ui: &mut egui::Ui) {
        let Some(view) = &self.view else { return };
        let count = view.count;
        let spread = self.pages.layout == Layout::Spread;
        let columns = if spread { 2 } else { 1 };
        let width = (ui.available_width() - 24.).max(40.) / columns as f32;
        let height = if spread {
            ui.available_height().min(width * 1.42)
        } else {
            (width * 1.42).max(ui.available_height() / (4. * self.zoom))
        };
        let size = Vec2::new(width, height) * self.zoom;
        let mut scroll = egui::ScrollArea::both().id_salt(("reading", self.id, spread));
        if !spread && let Some(page) = self.pages.jump.take() {
            scroll = scroll
                .vertical_scroll_offset((page - 1) as f32 * (size.y + ui.spacing().item_spacing.y));
        }
        let first = if spread {
            (self.page - 1) / 2 * 2 + 1
        } else {
            1
        };
        let rows = if spread { 1 } else { count };
        let mut open = None;
        let center = ui.clip_rect().center().y;
        scroll.show_rows(ui, size.y, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    for col in 0..columns {
                        let page = first + row + col;
                        if page > count {
                            break;
                        }
                        let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
                        if !spread && rect.top() <= center && rect.bottom() >= center {
                            self.page = page;
                        }
                        self.pages.tile(ui, &self.commands, (page, false), rect);
                        if r.clicked() {
                            open = Some(page);
                        }
                        r.on_hover_text("Klik untuk mengedit halaman");
                    }
                });
            }
        });
        if let Some(page) = open {
            self.page = page;
            self.pages.layout = Layout::Single;
        }
    }
}
