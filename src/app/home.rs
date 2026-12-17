use super::*;

impl VitoPdfApp {
    pub(super) fn open_document(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.editor = Some(crate::editor::Editor::new(ctx, Some(path)));
    }

    pub(super) fn pick_document(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_file()
        {
            self.open_document(ctx, path);
        }
    }

    pub(super) fn home_bar(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        let compact = ctx.available_rect().width() < 640.;
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            self.pick_document(ctx);
        }
        egui::TopBottomPanel::top("home_modes")
            .frame(
                egui::Frame::new()
                    .fill(p.surface_container_lowest)
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Buka PDF…").on_hover_text("Ctrl+O").clicked() {
                        self.pick_document(ctx);
                    }
                    if ui.button("Edit PDF").clicked() {
                        self.editor = Some(crate::editor::Editor::new(ctx, None));
                    }
                    if !compact {
                        if ui.button("Buat dari gambar").clicked() {
                            self.select_tool(Tool::ImagesToPdf);
                        }
                        if ui.button("Folder hasil").clicked() {
                            self.output_settings = true;
                        }
                    }
                    let find = ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .desired_width(if compact { 152. } else { 248. })
                            .hint_text("Cari alat atau perintah"),
                    );
                    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
                        find.request_focus();
                    }
                    if find.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.search.clear();
                    }
                });
            });
        if !compact {
            egui::SidePanel::left("all_tools")
                .resizable(false)
                .exact_width(222.)
                .frame(
                    egui::Frame::new()
                        .fill(p.surface_container_lowest)
                        .inner_margin(12),
                )
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.strong("Semua alat");
                        ui.add_space(8.);
                        self.tool_list(ui);
                    });
                });
        }
    }

    fn tool_list(&mut self, ui: &mut egui::Ui) {
        let q = self.search.trim().to_lowercase();
        let mut found = false;
        ui.spacing_mut().item_spacing.y = 4.;
        for tool in Tool::ALL {
            if !q.is_empty()
                && !tool.title().to_lowercase().contains(&q)
                && !tool.description().to_lowercase().contains(&q)
            {
                continue;
            }
            found = true;
            if tool_row(ui, tool, self.dark_mode) {
                self.select_tool(tool);
            }
        }
        if !found {
            ui.label("Alat tidak ditemukan.");
            if ui.button("Hapus pencarian").clicked() {
                self.search.clear();
            }
        }
    }

    pub(super) fn render_home_grid(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let width = ui.available_width();
        ui.label(rt_bold(
            "Selamat datang di VitoPDF",
            if width < 420. { 20. } else { 26. },
            p.on_surface,
        ));
        ui.label(rt_body(
            "Seret PDF ke sini untuk membaca atau mengeditnya di perangkat ini.",
            13.5,
            p.on_surface_variant,
        ));
        ui.add_space(12.);
        if ui.ctx().screen_rect().width() < 640. {
            ui.strong("Semua alat");
            self.tool_list(ui);
        } else {
            egui::Frame::new()
                .fill(p.surface_container_lowest)
                .corner_radius(12)
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_width(width - 32.);
                    ui.heading("Alat yang disarankan");
                    let tools = [
                        Tool::Merge,
                        Tool::Split,
                        Tool::Compress,
                        Tool::ImagesToPdf,
                        Tool::ReorderPages,
                        Tool::Watermark,
                    ];
                    let cols = if width >= 640. { 3 } else { 2 };
                    for row in tools.chunks(cols) {
                        ui.columns(cols, |columns| {
                            for (&tool, col) in row.iter().zip(columns) {
                                if tool_row(col, tool, self.dark_mode) {
                                    self.select_tool(tool);
                                }
                            }
                        });
                    }
                });
        }
        ui.add_space(16.);
        ui.horizontal_wrapped(|ui| {
            ui.heading("Terakhir dibuka");
            if !self.recent.is_empty() && ui.button("Bersihkan daftar").clicked() {
                self.recent.clear();
            }
        });
        if self.recent.is_empty() {
            ui.label("PDF yang dibuka selama sesi ini akan muncul di sini.");
        }
        let mut selected = None;
        for path in &self.recent {
            if document_row(ui, path, "", &p) {
                selected = Some(path.clone());
            }
        }
        if !self.output_files.is_empty() {
            ui.add_space(16.);
            ui.heading("Hasil terbaru");
            for item in self
                .output_files
                .iter()
                .filter(|f| {
                    f.path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
                })
                .take(5)
            {
                if document_row(ui, &item.path, &pdf_ops::format_bytes(item.size_bytes), &p) {
                    selected = Some(item.path.clone());
                }
            }
        }
        if let Some(path) = selected {
            self.open_document(ui.ctx(), path);
        }
    }
}

fn document_row(ui: &mut egui::Ui, path: &std::path::Path, meta: &str, p: &ThemePalette) -> bool {
    ui.separator();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.), egui::Sense::hover());
        draw_doc_icon(ui.painter(), rect, p.primary);
        let clicked = ui
            .add_sized(
                [(ui.available_width() - 96.).max(100.), 32.],
                egui::Label::new(name.as_ref())
                    .truncate()
                    .sense(egui::Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(path.display().to_string())
            .clicked();
        ui.weak(meta);
        clicked
    })
    .inner
}

fn tool_row(ui: &mut egui::Ui, tool: Tool, dark: bool) -> bool {
    let p = ThemePalette::from_dark(dark);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.), egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tool.title()));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 8, p.surface_container);
    }
    let center = rect.left_center() + Vec2::new(16., 0.);
    draw_tool_icon(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(24.)),
        tool,
        tool.display_accent(dark),
    );
    ui.painter().text(
        center + Vec2::new(20., 0.),
        egui::Align2::LEFT_CENTER,
        tool.title(),
        egui::TextStyle::Body.resolve(ui.style()),
        p.on_surface,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tool.description())
        .clicked()
}
