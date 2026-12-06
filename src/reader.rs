use crate::{pdf_ops, preview};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

enum Response {
    Page(usize, preview::Raster),
    Matches(Vec<(u32, String)>),
    Bookmarks(Vec<(usize, String)>),
}

pub struct Reader {
    path: PathBuf,
    page: usize,
    count: usize,
    zoom: f32,
    page_texture: Option<egui::TextureHandle>,
    query: String,
    matches: Option<Vec<(u32, String)>>,
    bookmarks: Option<Vec<(usize, String)>>,
    error: Option<String>,
    pending: Option<Receiver<Result<Response, String>>>,
}

impl Reader {
    pub fn open(ctx: &egui::Context, path: PathBuf, count: usize) -> Self {
        let mut reader = Self {
            path,
            page: 1,
            count,
            zoom: 1.0,
            page_texture: None,
            query: String::new(),
            matches: None,
            bookmarks: None,
            error: None,
            pending: None,
        };
        reader.render_page(ctx, 1);
        reader
    }

    fn load(
        &mut self,
        ctx: &egui::Context,
        action: impl FnOnce(PathBuf) -> Result<Response, String> + Send + 'static,
    ) {
        let ctx = ctx.clone();
        let path = self.path.clone();
        let (sender, receiver) = mpsc::channel();
        self.error = None;
        self.pending = Some(receiver);
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| action(path)))
                .unwrap_or_else(|_| Err("Pembaca PDF berhenti saat memproses file ini.".into()));
            let _ = sender.send(result);
            ctx.request_repaint();
        });
    }

    fn render_page(&mut self, ctx: &egui::Context, page: usize) {
        self.load(ctx, move |path| {
            preview::render_page(&path, page, 1600).map(|r| Response::Page(page, r))
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.pending else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Pembaca PDF berhenti.".into()),
        };
        self.pending = None;
        match result {
            Ok(Response::Page(page, raster)) => {
                self.page_texture = Some(crate::app::texture_from_raster(ctx, raster));
                self.page = page;
            }
            Ok(Response::Matches(matches)) => self.matches = Some(matches),
            Ok(Response::Bookmarks(bookmarks)) => self.bookmarks = Some(bookmarks),
            Err(error) => self.error = Some(error),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        self.poll(ctx);
        let mut open = true;
        let mut requested_page = self.page;
        let ready = self.pending.is_none();

        egui::Window::new("Pembaca PDF")
            .open(&mut open)
            .default_width(650.0_f32.min(ctx.screen_rect().width() - 28.0))
            .default_height(580.0_f32.min(ctx.screen_rect().height() - 45.0))
            .show(ctx, |ui| {
                ui.add(
                    egui::Label::new(self.path.file_name().unwrap_or_default().to_string_lossy())
                        .truncate(),
                );
                ui.add_enabled_ui(ready, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(self.page > 1, egui::Button::new("Sebelumnya"))
                            .clicked()
                        {
                            requested_page -= 1;
                        }
                        if ui
                            .add_enabled(self.page < self.count, egui::Button::new("Berikutnya"))
                            .clicked()
                        {
                            requested_page += 1;
                        }
                        ui.add(
                            egui::DragValue::new(&mut requested_page)
                                .range(1..=self.count)
                                .suffix(format!(" / {}", self.count)),
                        );
                        ui.add(egui::Slider::new(&mut self.zoom, 0.5..=2.0).text("Zoom"));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.query)
                                .desired_width(145.0)
                                .hint_text("Cari teks"),
                        );
                        if ui
                            .add_enabled(!self.query.trim().is_empty(), egui::Button::new("Cari"))
                            .clicked()
                        {
                            let query = self.query.clone();
                            self.matches = None;
                            self.load(ctx, move |path| {
                                pdf_ops::search_pages(&path, &query).map(Response::Matches)
                            });
                        }
                        if ui
                            .add_enabled(
                                self.bookmarks.is_none(),
                                egui::Button::new("Muat bookmark"),
                            )
                            .clicked()
                        {
                            self.load(ctx, move |path| {
                                pdf_ops::document_bookmarks(&path).map(Response::Bookmarks)
                            });
                        }
                    });
                    if let Some(matches) = &self.matches {
                        ui.collapsing(format!("{} halaman cocok", matches.len()), |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("search")
                                .max_height(120.0)
                                .show(ui, |ui| {
                                    for (page, snippet) in matches {
                                        if ui.button(format!("{page} · {snippet}")).clicked() {
                                            requested_page = *page as usize;
                                        }
                                    }
                                });
                        });
                    }
                    if let Some(bookmarks) = &self.bookmarks {
                        ui.collapsing(format!("Bookmark ({})", bookmarks.len()), |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("bookmarks")
                                .max_height(120.0)
                                .show(ui, |ui| {
                                    for (page, title) in bookmarks {
                                        if ui.button(title).clicked() {
                                            requested_page = *page;
                                        }
                                    }
                                });
                        });
                    }
                });
                if self.pending.is_some() {
                    ui.spinner();
                }
                if let Some(error) = &self.error {
                    ui.label(error);
                }
                if let Some(texture) = &self.page_texture {
                    let width = ui.available_width().max(1.0) * self.zoom;
                    let size = texture.size_vec2();
                    let shown = size * (width / size.x);
                    egui::ScrollArea::both()
                        .id_salt("page_image")
                        .show(ui, |ui| {
                            ui.image((texture.id(), shown));
                        });
                }
            });

        if open
            && self.pending.is_none()
            && requested_page != self.page
            && (1..=self.count).contains(&requested_page)
        {
            self.render_page(ctx, requested_page);
        }
        open
    }
}
