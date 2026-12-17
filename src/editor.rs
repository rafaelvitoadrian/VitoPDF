mod pages;
use pages::Layout;
mod annotations;
mod icons;
use crate::app::ThemePalette;
use crate::edit_session::{Change, EditSession, Inspector, View};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Vec2};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

enum Command {
    Tile(usize, bool, Sender<Result<crate::preview::Raster, String>>),
    Open(PathBuf, String),
    Navigate(usize),
    Inspect,
    Search(String),
    Edit(Change),
    Save(PathBuf),
    Export(PathBuf),
    Sign(PathBuf, String, PathBuf),
}

enum Event {
    View(View, Option<PathBuf>, Option<String>),
    Error(String),
}

enum Leave {
    Tab,
    Home,
    Close,
    Open(PathBuf, String),
}

pub enum EditorAction {
    NewTab(PathBuf),
    Switch(usize),
    CloseTab,
    Home,
    OutputSettings,
    Theme,
}

#[derive(Clone, Copy, PartialEq)]
enum Placement {
    Text,
    Note,
}

const ACTIONS: &[(&str, Inspector, Option<Placement>)] = &[
    ("Ekspor PDF", Inspector::Export, None),
    ("Anotasi", Inspector::Markup, None),
    ("Redaksi", Inspector::Redact, None),
    ("Cari teks", Inspector::Search, None),
    ("Bookmark", Inspector::Bookmarks, None),
    ("Atur halaman", Inspector::Pages, None),
    ("Edit teks", Inspector::Text, None),
    ("Tambah teks", Inspector::Text, Some(Placement::Text)),
    ("Komentar", Inspector::Comments, Some(Placement::Note)),
    ("Isi formulir", Inspector::Forms, None),
    ("Pindai & OCR", Inspector::Ocr, None),
    ("Lindungi PDF", Inspector::Protect, None),
    ("Tanda tangan", Inspector::Sign, None),
];

pub struct Editor {
    id: u64,
    pages: pages::Pages,
    palette: crate::palette::Palette,
    commands: Sender<(Command, Inspector)>,
    events: Receiver<Event>,
    busy: bool,
    source: Option<PathBuf>,
    view: Option<View>,
    texture: Option<egui::TextureHandle>,
    tab: Inspector,
    message: Option<(String, bool)>,
    password: String,
    leave: Option<Leave>,
    page: usize,
    zoom: f32,
    placement: Option<Placement>,
    at: Option<[f32; 2]>,
    selected: Option<u64>,
    draft: String,
    font_size: f32,
    left: bool,
    right: bool,
    query: String,
    searched: bool,
    compact_details: bool,
    protection: String,
    marks: annotations::Marks,
    certificate: Option<PathBuf>,
}

impl Editor {
    pub fn new(ctx: &egui::Context, source: Option<PathBuf>) -> Self {
        let (commands, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let worker_ctx = ctx.clone();
        std::thread::spawn(move || worker(rx, tx, &worker_ctx));
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let mut editor = Self {
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            pages: Default::default(),
            palette: Default::default(),
            commands,
            events,
            busy: false,
            source: None,
            view: None,
            texture: None,
            tab: Inspector::Pages,
            message: None,
            password: String::new(),
            leave: None,
            page: 1,
            zoom: 1.0,
            placement: None,
            at: None,
            selected: None,
            draft: String::new(),
            font_size: 14.0,
            left: true,
            right: true,
            query: String::new(),
            searched: false,
            compact_details: false,
            protection: String::new(),
            marks: Default::default(),
            certificate: None,
        };
        if let Some(path) = source {
            editor.request(Command::Open(path, String::new()));
        }
        editor
    }

    pub fn suspend(&mut self) {
        // Keep the editable document and current page, drop offscreen previews.
        self.pages.invalidate();
    }

    pub fn source(&self) -> Option<&PathBuf> {
        self.source.as_ref()
    }

    fn request(&mut self, command: Command) {
        if self.busy {
            return;
        }
        if matches!(command, Command::Edit(_) | Command::Open(..)) {
            self.pages.invalidate();
        }
        if matches!(command, Command::Edit(_)) {
            self.searched = false;
        }
        self.message = None;
        self.busy = self.commands.send((command, self.tab)).is_ok();
        if !self.busy {
            self.message = Some((
                "Proses editor berhenti. Buka kembali Edit PDF.".into(),
                true,
            ));
        }
    }

    fn receive(&mut self, ctx: &egui::Context) {
        if !self.busy {
            return;
        }
        let event = match self.events.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Event::Error("Proses editor berhenti.".into()),
        };
        self.busy = false;
        match event {
            Event::Error(error) => {
                if let Some(view) = &self.view {
                    self.page = view.page;
                }
                self.message = Some((error, true));
            }
            Event::View(mut view, opened, message) => {
                if let Some(path) = opened {
                    self.pages = Default::default();
                    self.zoom = 1.;
                    self.marks = Default::default();
                    self.source = Some(path);
                    self.draft.clear();
                    self.protection.clear();
                    self.certificate = None;
                    self.query.clear();
                    self.searched = false;
                    self.password.clear();
                }
                if let Some(raster) = view.raster.take() {
                    self.texture = match raster {
                        Ok(image) => Some(crate::app::texture_from_raster(ctx, image)),
                        Err(error) => {
                            self.message = Some((error, true));
                            None
                        }
                    };
                    self.marks.strokes.clear();
                    self.selected = None;
                    self.at = None;
                }
                if let Some(message) = message {
                    self.message = Some((message, false));
                }
                if self.pages.layout == Layout::Single || self.page > view.count {
                    self.page = view.page;
                }
                self.view = Some(view);
            }
        }
    }

    fn dirty(&self) -> bool {
        self.view.as_ref().is_some_and(|view| view.dirty)
    }

    fn change_tab(&mut self, tab: Inspector, placement: Option<Placement>) {
        if self.busy {
            return;
        }
        self.pages.layout = Layout::Single;
        self.right = true;
        if self.view.as_ref().is_some_and(|v| v.page != self.page) {
            self.protection.clear();
            self.certificate = None;
            self.tab = tab;
            self.placement = placement;
            self.marks = Default::default();
            self.draft.clear();
            self.request(Command::Navigate(self.page));
            return;
        }
        if self.tab == tab && self.placement == placement {
            return;
        }
        self.protection.clear();
        self.certificate = None;
        let refresh = tab != self.tab;
        self.marks = Default::default();
        self.tab = tab;
        self.placement = placement;
        self.selected = None;
        self.at = None;
        self.draft.clear();
        if refresh {
            self.request(Command::Inspect);
        }
    }

    fn pick_pdf(&mut self, output_dir: &Path) {
        let Some(path) = rfd::FileDialog::new()
            .set_directory(output_dir)
            .add_filter("PDF", &["pdf"])
            .pick_file()
        else {
            return;
        };
        let next = Leave::Open(path, std::mem::take(&mut self.password));
        if self.dirty() {
            self.leave = Some(next);
        } else if let Leave::Open(path, password) = next {
            self.request(Command::Open(path, password));
        }
    }

    fn save(&mut self, output_dir: &Path, pick: bool) {
        let Some(path) = &self.source else { return };
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("dokumen");
        let output = if pick {
            let Some(path) = rfd::FileDialog::new()
                .set_directory(output_dir)
                .add_filter("PDF", &["pdf"])
                .set_file_name(format!("{stem}-edit.pdf"))
                .save_file()
            else {
                return;
            };
            if path.extension().is_none() {
                path.with_extension("pdf")
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
            {
                path
            } else {
                self.message = Some(("Gunakan ekstensi .pdf untuk file hasil.".into(), true));
                return;
            }
        } else {
            crate::pdf_ops::build_unique_output_path(output_dir, stem, "edit")
        };
        self.request(Command::Save(output));
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        output_dir: &Path,
        dark: bool,
        updates: &mut crate::update::Updates,
        others: &[Editor],
    ) -> Option<EditorAction> {
        self.pages.poll(ctx);
        self.receive(ctx);
        let mut action = None;
        if !self.busy && self.view.is_some() && self.leave.is_none() {
            let mut labels: Vec<_> = ACTIONS.iter().map(|v| v.0).collect();
            labels.extend([
                "Satu halaman",
                "Gulir berkelanjutan",
                "Dua halaman",
                "Ganti tema",
                "Update VitoPDF",
            ]);
            if let Some(i) = self.palette.show(ctx, &labels) {
                if let Some(&(_, tab, place)) = ACTIONS.get(i) {
                    self.change_tab(tab, place);
                    self.compact_details = true;
                } else {
                    match i - ACTIONS.len() {
                        0 => self.set_layout(Layout::Single),
                        1 => self.set_layout(Layout::Continuous),
                        2 => self.set_layout(Layout::Spread),
                        3 => action = Some(EditorAction::Theme),
                        _ => updates.check(ctx),
                    }
                }
            }
        }
        let other_dirty = others.iter().position(Editor::dirty);
        let close = ctx.input(|i| i.viewport().close_requested());
        if close && let Some(index) = other_dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.busy && self.leave.is_none() && !self.dirty() {
                return Some(EditorAction::Switch(index));
            }
        }
        if close && other_dirty.is_some() && self.dirty() && !self.busy {
            self.leave = Some(Leave::Tab);
        }
        if close && other_dirty.is_none() && (self.dirty() || self.busy) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.busy {
                self.leave = Some(Leave::Close);
            }
        }
        if self.pages.layout == Layout::Single
            && !self.busy
            && self.view.as_ref().is_some_and(|v| v.page != self.page)
        {
            self.request(Command::Navigate(self.page));
        }
        let can_edit = !self.busy
            && self.leave.is_none()
            && self
                .view
                .as_ref()
                .is_some_and(|view| view.read_only.is_none());
        if can_edit && !ctx.wants_keyboard_input() {
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
                self.save(output_dir, false);
            } else if ctx.input_mut(|input| {
                input.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::Z,
                )
            }) && self.view.as_ref().is_some_and(|view| view.redo)
            {
                self.request(Command::Edit(Change::Redo));
            } else if ctx
                .input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Z))
                && self.view.as_ref().is_some_and(|view| view.undo)
            {
                self.request(Command::Edit(Change::Undo));
            }
        }

        let p = ThemePalette::from_dark(dark);
        let wide = ctx.available_rect().width() >= 900.;
        if !self.busy
            && self.view.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F))
        {
            self.change_tab(Inspector::Search, None);
            if !wide {
                self.compact_details = true;
            }
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("find_pdf")));
        }
        egui::TopBottomPanel::top("editor_tabs")
            .frame(
                egui::Frame::new()
                    .fill(p.surface_container)
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().button_padding.x = 6.;
                ui.horizontal_wrapped(|ui| {
                    self.navigation(ui, output_dir, &mut action, other_dirty);
                    if !others.is_empty() || (wide && self.source.is_some()) {
                        let width = if wide {
                            (ui.available_size_before_wrap().x - 264.).max(160.)
                        } else {
                            ui.available_width().min(220.)
                        };
                        ui.allocate_ui(Vec2::new(width, 32.), |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("document_tabs")
                                .max_width(width)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let mut tabs: Vec<_> = others
                                            .iter()
                                            .enumerate()
                                            .map(|(i, e)| (Some(i), e))
                                            .collect();
                                        tabs.push((None, &*self));
                                        tabs.sort_by_key(|(_, e)| e.id);
                                        for (index, e) in tabs {
                                            let path = e
                                                .source()
                                                .map(|p| p.as_path())
                                                .unwrap_or(Path::new("Dokumen"));
                                            let name = path
                                                .file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy();
                                            let label = format!(
                                                "{}{}",
                                                name,
                                                if e.dirty() { " •" } else { "" }
                                            );
                                            let button = egui::Button::new(label)
                                                .truncate()
                                                .frame(index.is_none())
                                                .fill(if index.is_none() {
                                                    p.surface_container_lowest
                                                } else {
                                                    Color32::TRANSPARENT
                                                });
                                            let r = ui
                                                .add_sized([145., 30.], button)
                                                .on_hover_text(path.display().to_string());
                                            if r.clicked()
                                                && let Some(i) = index
                                            {
                                                action = Some(EditorAction::Switch(i));
                                            }
                                        }
                                    });
                                });
                        });
                    }
                    if !others.is_empty()
                        && ui
                            .add_enabled(
                                !self.busy && self.leave.is_none(),
                                egui::Button::new("Tutup tab"),
                            )
                            .clicked()
                    {
                        if self.dirty() {
                            self.leave = Some(Leave::Tab);
                        } else {
                            action = Some(EditorAction::CloseTab);
                        }
                    }
                    if wide {
                        ui.add_space((ui.available_size_before_wrap().x - 136.).max(0.));
                    }
                    updates.button(ui);
                    if crate::app::theme_toggle_button(ui, dark, &p, false) {
                        action = Some(EditorAction::Theme);
                    }
                });
            });
        egui::TopBottomPanel::top("editor_header")
            .frame(
                egui::Frame::new()
                    .fill(p.surface_container_lowest)
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().button_padding.x = 7.;
                ui.horizontal_wrapped(|ui| {
                    if wide && self.view.is_some() {
                        let mode = |ui: &mut egui::Ui, label: &str, active: bool| {
                            let response = ui.add(
                                egui::Button::new(
                                    RichText::new(label).text_style(egui::TextStyle::Body),
                                )
                                .frame(false),
                            );
                            if active {
                                let rect = response.rect;
                                ui.painter().line_segment(
                                    [rect.left_bottom(), rect.right_bottom()],
                                    egui::Stroke::new(2_f32, p.primary),
                                );
                            }
                            response.clicked()
                        };
                        let toolbar_mode = matches!(
                            self.tab,
                            Inspector::Text
                                | Inspector::Forms
                                | Inspector::Sign
                                | Inspector::Search
                        ) && self.right;
                        if mode(ui, "Semua alat", self.left && !toolbar_mode) {
                            self.left = !self.left;
                        }
                        if mode(ui, "Baca", !self.left && !self.right) && !self.busy {
                            self.left = false;
                            self.right = false;
                            self.change_tab(Inspector::Pages, None);
                            self.right = false;
                        }
                        self.view_menu(ui);
                        for (label, tab) in [
                            ("Edit", Inspector::Text),
                            ("Formulir", Inspector::Forms),
                            ("Tanda tangan", Inspector::Sign),
                            ("Cari teks", Inspector::Search),
                        ] {
                            if mode(ui, label, self.tab == tab && self.right) {
                                self.change_tab(tab, None);
                            }
                        }
                        ui.separator();
                    }
                    if wide {
                        ui.add_space((ui.available_size_before_wrap().x - 325.).max(0.));
                    }
                    self.save_buttons(ui, output_dir, can_edit);
                });
                if let Some((message, error)) = &self.message {
                    let color = if *error {
                        ui.visuals().error_fg_color
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    ui.add(egui::Label::new(RichText::new(message).color(color)).truncate())
                        .on_hover_text(message);
                }
            });

        if self.view.is_some() {
            if wide {
                let side = egui::Frame::new()
                    .fill(p.surface_container_lowest)
                    .inner_margin(12);
                if self.left {
                    egui::SidePanel::left("editor_tools")
                        .frame(side)
                        .exact_width(216.)
                        .resizable(false)
                        .show(ctx, |ui| self.tools(ui, can_edit));
                }
                egui::SidePanel::right("view_rail")
                    .frame(
                        egui::Frame::new()
                            .fill(p.surface_container_lowest)
                            .inner_margin(6),
                    )
                    .exact_width(54.)
                    .resizable(false)
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("rail_scroll")
                            .show(ui, |ui| self.rail(ui, can_edit));
                    });
                if self.right {
                    egui::SidePanel::right("editor_properties")
                        .frame(side)
                        .exact_width(270.)
                        .resizable(false)
                        .show(ctx, |ui| self.properties(ui, can_edit));
                }
            }
            egui::CentralPanel::default().show(ctx, |ui| {
                if !wide {
                    self.view_menu(ui);
                    ui.collapsing("Alat edit", |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("compact_tools")
                            .max_height(140.)
                            .show(ui, |ui| self.tool_buttons(ui, can_edit));
                    });
                    let reveal = std::mem::take(&mut self.compact_details);
                    egui::CollapsingHeader::new("Properti")
                        .open(reveal.then_some(true))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("editor_compact_inspector")
                                .max_height(180.0)
                                .show(ui, |ui| self.inspector(ui, can_edit));
                        });
                }
                if self.pages.layout != Layout::Single {
                    if !wide {
                        ui.horizontal(|ui| {
                            if ui.button("Sebelumnya").clicked() {
                                self.page = self.page.saturating_sub(1).max(1);
                            }
                            if ui.button("Berikutnya").clicked() {
                                self.page =
                                    (self.page + 1).min(self.view.as_ref().map_or(1, |v| v.count));
                            }
                            if ui.button("Edit halaman").clicked() {
                                self.set_layout(Layout::Single);
                            }
                        });
                    }
                    self.reading(ui);
                    return;
                }
                if wide
                    && ui.available_width() > 490.
                    && (self.left || self.right)
                    && self.zoom <= 1.
                {
                    let origin = ui.min_rect().min + Vec2::splat(12.);
                    egui::Area::new(egui::Id::new("quick_tools"))
                        .fixed_pos(origin)
                        .movable(false)
                        .show(ctx, |ui| {
                            egui::Frame::new()
                                .fill(p.surface_container_lowest)
                                .corner_radius(8)
                                .inner_margin(4)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 4.;
                                    ui.add_enabled_ui(!self.busy, |ui| {
                                        for (label, tab, place) in [
                                            ("Edit teks", Inspector::Text, None),
                                            ("Tambah teks", Inspector::Text, Some(Placement::Text)),
                                            (
                                                "Komentar",
                                                Inspector::Comments,
                                                Some(Placement::Note),
                                            ),
                                            ("Tanda tangan", Inspector::Sign, None),
                                        ] {
                                            if icons::action(
                                                ui,
                                                label,
                                                tab,
                                                self.right
                                                    && self.tab == tab
                                                    && self.placement == place,
                                                true,
                                            ) {
                                                self.change_tab(tab, place);
                                            }
                                        }
                                    });
                                });
                        });
                }
                self.canvas(ui, dark, wide);
            });
        } else {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(46.0);
                    ui.heading("Edit PDF");
                    ui.label("Buka dokumen untuk mengedit isi dan susunan halamannya.");
                    ui.add_space(10.0);
                    ui.add_enabled_ui(!self.busy, |ui| {
                        if ui.button("Pilih PDF…").clicked() {
                            self.pick_pdf(output_dir);
                        }
                        ui.collapsing("Kata sandi PDF (opsional)", |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.password)
                                    .password(true)
                                    .hint_text("Kata sandi"),
                            );
                        });
                    });
                });
            });
        }

        if !self.busy && self.leave.is_none() && action.is_none() {
            let dropped = ctx.input(|input| {
                input
                    .raw
                    .dropped_files
                    .iter()
                    .filter_map(|file| file.path.clone())
                    .find(|path| {
                        path.extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
                    })
            });
            if let Some(path) = dropped {
                let password = std::mem::take(&mut self.password);
                if self.dirty() {
                    self.leave = Some(Leave::Open(path, password));
                } else {
                    self.request(Command::Open(path, password));
                }
            }
        }

        if self.leave.is_some() {
            let modal = egui::Modal::new(egui::Id::new("discard_editor")).show(ctx, |ui| {
                ui.heading("Perubahan belum disimpan");
                ui.label("Kembali ke editor untuk menyimpan, atau buang perubahan.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Kembali ke editor").clicked() {
                        self.leave = None;
                    }
                    if ui.button("Buang perubahan").clicked() {
                        match self.leave.take() {
                            Some(Leave::Tab) => action = Some(EditorAction::CloseTab),
                            Some(Leave::Home) => action = Some(EditorAction::Home),
                            Some(Leave::Close) => {
                                self.view = None;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            Some(Leave::Open(path, password)) => {
                                self.request(Command::Open(path, password))
                            }
                            None => {}
                        }
                    }
                });
            });
            if modal.should_close() {
                self.leave = None;
            }
        }
        // A background tab must never have a pending edit or an unresolved discard prompt.
        if self.busy || self.leave.is_some() {
            None
        } else {
            action
        }
    }

    fn view_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Tampilan", |ui| {
            for (name, layout) in [
                ("Satu halaman", Layout::Single),
                ("Gulir berkelanjutan", Layout::Continuous),
                ("Dua halaman", Layout::Spread),
            ] {
                if ui
                    .add_enabled(!self.busy, egui::Button::new(name))
                    .clicked()
                {
                    self.set_layout(layout);
                    ui.close_menu();
                }
            }
        });
    }
    fn set_layout(&mut self, layout: Layout) {
        self.pages.layout = layout;
        self.pages.jump = Some(self.page);
        if layout != Layout::Single {
            self.left = false;
            self.right = false;
        }
    }
    fn navigation(
        &mut self,
        ui: &mut egui::Ui,
        output_dir: &Path,
        action: &mut Option<EditorAction>,
        other_dirty: Option<usize>,
    ) {
        ui.add_enabled_ui(!self.busy && self.leave.is_none(), |ui| {
            if ui.button("‹ Beranda").clicked() {
                if self.dirty() && other_dirty.is_some() {
                    self.leave = Some(Leave::Tab);
                } else if let Some(index) = other_dirty {
                    *action = Some(EditorAction::Switch(index));
                } else if self.dirty() {
                    self.leave = Some(Leave::Home);
                } else {
                    *action = Some(EditorAction::Home);
                }
            }
            ui.menu_button("Buka PDF", |ui| {
                if self.source.is_some() && ui.button("Buka di tab baru…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .pick_file()
                    {
                        *action = Some(EditorAction::NewTab(path));
                    }
                    ui.close_menu();
                }
                if ui.button("Pilih PDF…").clicked() {
                    self.pick_pdf(output_dir);
                    ui.close_menu();
                }
                if ui.ctx().screen_rect().width() < 540. && ui.button("Folder hasil").clicked() {
                    *action = Some(EditorAction::OutputSettings);
                    ui.close_menu();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.password)
                        .password(true)
                        .hint_text("Kata sandi opsional"),
                );
            });
            if ui.ctx().screen_rect().width() >= 540. && ui.button("Folder hasil").clicked() {
                *action = Some(EditorAction::OutputSettings);
            }
        });
    }

    fn save_buttons(&mut self, ui: &mut egui::Ui, output_dir: &Path, editable: bool) {
        let enabled = editable && !self.busy && self.leave.is_none();
        let normal = &ui.visuals().widgets.inactive;
        let (text, fill) = if enabled {
            let p = ThemePalette::from_dark(ui.visuals().dark_mode);
            (p.on_primary_btn, p.primary_btn)
        } else {
            (normal.fg_stroke.color, normal.bg_fill)
        };
        let save = egui::Button::new(RichText::new("Simpan salinan").color(text)).fill(fill);
        if ui.add_enabled(enabled, save).clicked() {
            self.save(output_dir, false);
        }
        if ui
            .add_enabled(enabled && !self.busy, egui::Button::new("Simpan sebagai…"))
            .clicked()
        {
            self.save(output_dir, true);
        }
        if self.busy {
            ui.spinner();
        }
    }

    fn tools(&mut self, ui: &mut egui::Ui, editable: bool) {
        ui.horizontal(|ui| {
            if ui.button("Alat").clicked() {
                self.pages.thumbs = false;
            }
            if ui.button("Halaman").clicked() {
                self.pages.thumbs = true;
                self.set_layout(Layout::Single);
            }
        });
        ui.separator();
        if self.pages.thumbs {
            self.thumbnails(ui, editable && self.pages.layout == Layout::Single);
        } else {
            egui::ScrollArea::vertical()
                .id_salt("edit_tools_scroll")
                .show(ui, |ui| self.tool_buttons(ui, editable));
        }
    }

    fn tool_buttons(&mut self, ui: &mut egui::Ui, editable: bool) {
        ui.add_enabled_ui(!self.busy && self.leave.is_none(), |ui| {
            for &(label, tab, place) in ACTIONS {
                let selected = self.tab == tab && self.placement == place;
                if icons::action(ui, label, tab, selected && self.right, false) {
                    self.change_tab(tab, place);
                    self.compact_details = true;
                }
            }
            ui.separator();
            let undo = self.view.as_ref().is_some_and(|view| view.undo);
            let redo = self.view.as_ref().is_some_and(|view| view.redo);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(editable && undo, egui::Button::new("Urungkan"))
                    .clicked()
                {
                    self.request(Command::Edit(Change::Undo));
                }
                if ui
                    .add_enabled(editable && redo, egui::Button::new("Ulangi"))
                    .clicked()
                {
                    self.request(Command::Edit(Change::Redo));
                }
            });
        });
    }

    fn properties(&mut self, ui: &mut egui::Ui, editable: bool) {
        egui::ScrollArea::vertical()
            .id_salt("editor_properties_scroll")
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.strong(match self.tab {
                        Inspector::Pages => "Atur halaman",
                        Inspector::Text => "Edit teks",
                        Inspector::Forms => "Formulir",
                        Inspector::Comments => "Komentar",
                        Inspector::Search => "Cari teks",
                        Inspector::Bookmarks => "Bookmark",
                        Inspector::Protect => "Lindungi PDF",
                        Inspector::Ocr => "Pindai & OCR",
                        Inspector::Sign => "Tanda tangan",
                        Inspector::Export => "Ekspor PDF",
                        Inspector::Redact => "Redaksi",
                        Inspector::Markup => "Anotasi",
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Tutup").clicked() {
                            self.right = false;
                        }
                    });
                });
                ui.separator();
                self.inspector(ui, editable);
            });
    }

    fn inspector(&mut self, ui: &mut egui::Ui, editable: bool) {
        let Some(view) = &self.view else { return };
        if self.busy {
            return;
        }
        let page = view.page;
        let count = view.count;
        if let Some(reason) = &view.read_only {
            ui.label(reason);
        }
        if self.tab == Inspector::Pages {
            ui.strong(format!("Halaman {page} dari {count}"));
            ui.label(format!("{:.0} × {:.0} pt", view.size[0], view.size[1]));
            ui.add_space(6.0);
            ui.add_enabled_ui(editable, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Putar kiri").clicked() {
                        self.request(Command::Edit(Change::Rotate(-90)));
                    }
                    if ui.button("Putar kanan").clicked() {
                        self.request(Command::Edit(Change::Rotate(90)));
                    }
                    if ui
                        .add_enabled(page > 1, egui::Button::new("Geser naik"))
                        .clicked()
                    {
                        self.request(Command::Edit(Change::Move(-1)));
                    }
                    if ui
                        .add_enabled(page < count, egui::Button::new("Geser turun"))
                        .clicked()
                    {
                        self.request(Command::Edit(Change::Move(1)));
                    }
                });
                if ui.button("Duplikasi halaman").clicked() {
                    self.request(Command::Edit(Change::Duplicate));
                }
                if ui.button("Sisipkan halaman kosong").clicked() {
                    self.request(Command::Edit(Change::Blank));
                }
                if ui.button("Sisipkan dari PDF…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .pick_file()
                {
                    self.request(Command::Edit(Change::Insert(path)));
                }
                if ui
                    .add_enabled(count > 1, egui::Button::new("Hapus halaman"))
                    .clicked()
                {
                    self.request(Command::Edit(Change::Delete));
                }
            });
            return;
        }

        let details = match &view.detail {
            Ok(items) => items.clone(),
            Err(error) => {
                ui.label(error);
                std::sync::Arc::from([])
            }
        };
        match self.tab {
            Inspector::Pages => {}
            Inspector::Search => {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .id(egui::Id::new("find_pdf"))
                        .hint_text("Cari dalam PDF")
                        .desired_width(f32::INFINITY),
                );
                if field.changed() {
                    self.searched = false;
                }
                if !self.query.trim().is_empty()
                    && (ui.button("Cari").clicked()
                        || field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.searched = true;
                    self.request(Command::Search(self.query.trim().into()));
                }
                if self.searched && !self.busy {
                    ui.label(format!("{} hasil", details.len()));
                    for hit in details.iter() {
                        if let Some(n) = hit["page"].as_u64()
                            && ui
                                .link(format!(
                                    "Hal. {n}   {}",
                                    hit["text"].as_str().unwrap_or_default()
                                ))
                                .clicked()
                        {
                            self.page = n as usize;
                        }
                    }
                }
            }
            Inspector::Bookmarks => {
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft)
                        .hint_text("Nama bookmark")
                        .desired_width(f32::INFINITY),
                );
                if ui
                    .add_enabled(
                        editable && !self.draft.trim().is_empty(),
                        egui::Button::new(format!("Tandai halaman {page}")),
                    )
                    .clicked()
                {
                    let title = std::mem::take(&mut self.draft);
                    self.request(Command::Edit(Change::Bookmark(title)));
                }
                ui.separator();
                if details.is_empty() {
                    ui.label("Belum ada bookmark.");
                }
                let mut stack: Vec<_> = details.iter().rev().collect();
                while let Some(item) = stack.pop() {
                    let title = item["title"].as_str().unwrap_or_default();
                    if let Some(n) = item["page"].as_u64() {
                        if ui.link(format!("{n}   {title}")).clicked() {
                            self.page = n as usize;
                        }
                    } else {
                        ui.label(title);
                    }
                    if let Some(items) = item["children"].as_array() {
                        stack.extend(items.iter().rev());
                    }
                }
            }
            Inspector::Ocr => {
                ui.label(format!("Kenali teks pada halaman {page} agar dapat dicari. Halaman yang sudah berisi teks akan dilewati."));
                if ui
                    .add_enabled(
                        editable && cfg!(embedded_ocr),
                        egui::Button::new("Kenali teks"),
                    )
                    .clicked()
                {
                    self.request(Command::Edit(Change::Ocr));
                }
                if !cfg!(embedded_ocr) {
                    ui.label("Gunakan build dengan model OCR tertanam.");
                }
            }
            Inspector::Export => self.exports(ui),
            Inspector::Markup => self.markup(ui, editable),
            Inspector::Redact => self.redact(ui, editable),
            Inspector::Sign => {
                self.visual_signature(ui, editable);
                ui.label(
                    "Tandatangani salinan dengan sertifikat PKCS#12. Dokumen kerja tetap terbuka.",
                );
                if ui.button("Pilih sertifikat…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("PKCS#12", &["p12", "pfx"])
                        .pick_file()
                {
                    self.certificate = Some(path);
                    self.protection.clear();
                }
                if let Some(path) = self.certificate.clone() {
                    ui.label(path.file_name().unwrap_or_default().to_string_lossy());
                    ui.add(
                        egui::TextEdit::singleline(&mut self.protection)
                            .password(true)
                            .hint_text("Kata sandi sertifikat")
                            .desired_width(f32::INFINITY),
                    );
                    if ui
                        .add_enabled(editable, egui::Button::new("Tandatangani salinan…"))
                        .clicked()
                        && let Some(output) = rfd::FileDialog::new()
                            .add_filter("PDF", &["pdf"])
                            .set_file_name("signed.pdf")
                            .save_file()
                    {
                        if output
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
                        {
                            let password = std::mem::take(&mut self.protection);
                            self.request(Command::Sign(path, password, output));
                        } else {
                            self.message = Some(("Gunakan ekstensi .pdf.".into(), true));
                        }
                    }
                }
            }
            Inspector::Protect => {
                ui.label("Tetapkan kata sandi untuk membuka salinan PDF. Simpan salinan setelah menerapkan.");
                ui.add(
                    egui::TextEdit::singleline(&mut self.protection)
                        .password(true)
                        .hint_text("Kata sandi baru")
                        .desired_width(f32::INFINITY),
                );
                if ui
                    .add_enabled(
                        editable && !self.protection.is_empty(),
                        egui::Button::new("Terapkan perlindungan"),
                    )
                    .clicked()
                {
                    let password = std::mem::take(&mut self.protection);
                    self.request(Command::Edit(Change::Protect(password)));
                }
            }
            Inspector::Text if self.placement == Some(Placement::Text) => {
                self.place_editor(ui, editable, Placement::Text)
            }
            Inspector::Text => {
                ui.strong("Teks halaman");
                if details.is_empty() {
                    ui.label("Tidak ada teks yang bisa dipilih pada halaman ini.");
                }
                if let Some(paragraph) = self.selected {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.draft)
                            .desired_width(f32::INFINITY)
                            .desired_rows(3),
                    );
                    if ui
                        .add_enabled(editable, egui::Button::new("Terapkan teks"))
                        .clicked()
                    {
                        self.request(Command::Edit(Change::EditText {
                            paragraph,
                            text: self.draft.clone(),
                        }));
                    }
                    ui.separator();
                } else if !details.is_empty() {
                    ui.weak("Pilih teks di halaman atau dari daftar.");
                }
                egui::ScrollArea::vertical()
                    .id_salt("paragraphs")
                    .max_height(292.0)
                    .show(ui, |ui| {
                        for item in details.iter() {
                            let Some(id) = item["paragraph"].as_u64() else {
                                continue;
                            };
                            let body = item["editor_text"].as_str().unwrap_or_default();
                            let first_line = body.lines().next().unwrap_or(body);
                            let label: String = first_line.chars().take(38).collect();
                            let active = self.selected == Some(id);
                            let label = RichText::new(label).color(if active {
                                Color32::WHITE
                            } else {
                                ui.visuals().text_color()
                            });
                            if ui
                                .selectable_label(active, label)
                                .on_hover_text(body)
                                .clicked()
                            {
                                self.selected = Some(id);
                                self.draft = body.into();
                            }
                        }
                    });
            }
            Inspector::Comments => {
                self.place_editor(ui, editable, Placement::Note);
                ui.separator();
                ui.strong("Komentar halaman");
                if details.is_empty() {
                    ui.label("Belum ada komentar.");
                }
                for item in details.iter() {
                    ui.label(
                        item["contents"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("Anotasi"),
                    );
                    if let Some(index) = item["index"].as_u64()
                        && ui
                            .add_enabled(editable, egui::Button::new("Hapus komentar"))
                            .clicked()
                    {
                        self.request(Command::Edit(Change::DeleteNote(index)));
                    }
                    ui.separator();
                }
            }
            Inspector::Forms => {
                ui.strong("Formulir halaman");
                if details.is_empty() {
                    ui.label("Tidak ada field formulir pada halaman ini.");
                }
                for field in details.iter() {
                    self.form_field(ui, field, editable);
                }
            }
        }
    }

    fn form_field(&mut self, ui: &mut egui::Ui, field: &Value, editable: bool) {
        let Some(name) = field["name"].as_str() else {
            return;
        };
        ui.push_id(name, |ui| {
            ui.label(name);
            let editable = editable && !field["read_only"].as_bool().unwrap_or(false);
            match field["type"].as_str().unwrap_or_default() {
                "checkbox" => {
                    let mut checked = field["value"].as_bool().unwrap_or(false);
                    if ui
                        .add_enabled(editable, egui::Checkbox::new(&mut checked, "Dicentang"))
                        .changed()
                    {
                        self.request(Command::Edit(Change::Fill {
                            name: name.into(),
                            value: checked.into(),
                        }));
                    }
                }
                "list" if field["multi_select"].as_bool().unwrap_or(false) => {
                    let options = field["options"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    let mut values: Vec<String> = field["value"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect();
                    ui.add_enabled_ui(editable, |ui| {
                        for option in options {
                            let Some(value) = option["value"].as_str() else {
                                continue;
                            };
                            let mut enabled = values.iter().any(|item| item == value);
                            if ui
                                .checkbox(&mut enabled, option["label"].as_str().unwrap_or(value))
                                .changed()
                            {
                                if enabled {
                                    values.push(value.to_owned());
                                } else {
                                    values.retain(|item| item != value);
                                }
                                self.request(Command::Edit(Change::Fill {
                                    name: name.to_owned(),
                                    value: serde_json::json!(values),
                                }));
                            }
                        }
                    });
                }
                "text" | "combo" | "radio" | "list" => {
                    let current = field["value"].as_str().unwrap_or_default();
                    let mut draft = ui
                        .data(|data| data.get_temp::<String>(ui.id()))
                        .unwrap_or_else(|| current.into());
                    ui.add_enabled_ui(editable, |ui| {
                        if let Some(options) = field["options"].as_array()
                            && !options.is_empty()
                        {
                            egui::ComboBox::from_id_salt("form_option")
                                .selected_text(&draft)
                                .show_ui(ui, |ui| {
                                    for option in options {
                                        if let Some(value) =
                                            option.as_str().or_else(|| option["value"].as_str())
                                        {
                                            ui.selectable_value(
                                                &mut draft,
                                                value.to_owned(),
                                                option["label"].as_str().unwrap_or(value),
                                            );
                                        }
                                    }
                                });
                        } else {
                            ui.add(
                                egui::TextEdit::singleline(&mut draft).desired_width(f32::INFINITY),
                            );
                        }
                        if ui
                            .add_enabled(draft != current, egui::Button::new("Terapkan nilai"))
                            .clicked()
                        {
                            self.request(Command::Edit(Change::Fill {
                                name: name.into(),
                                value: draft.clone().into(),
                            }));
                        }
                    });
                    if self.busy {
                        ui.data_mut(|data| data.remove::<String>(ui.id()));
                    } else {
                        ui.data_mut(|data| data.insert_temp(ui.id(), draft));
                    }
                }
                _ => {
                    ui.weak("Field hanya dapat dilihat di editor.");
                }
            }
            ui.separator();
        });
    }

    fn place_editor(&mut self, ui: &mut egui::Ui, editable: bool, mode: Placement) {
        ui.strong(if mode == Placement::Text {
            "Teks baru"
        } else {
            "Catatan"
        });
        ui.weak("Klik lokasi pada halaman, lalu isi teks.");
        ui.add_enabled(
            editable,
            egui::TextEdit::multiline(&mut self.draft)
                .desired_width(f32::INFINITY)
                .desired_rows(3),
        );
        if mode == Placement::Text {
            ui.add(egui::Slider::new(&mut self.font_size, 6.0..=56.0).text("pt"));
        }
        if let Some(at) = self.at
            && ui
                .add_enabled(
                    editable && !self.draft.trim().is_empty(),
                    egui::Button::new("Tambahkan"),
                )
                .clicked()
        {
            let text = self.draft.clone();
            let change = if mode == Placement::Text {
                Change::AddText {
                    at,
                    text,
                    size: self.font_size,
                }
            } else {
                Change::Note { at, text }
            };
            self.request(Command::Edit(change));
        }
    }

    fn rail(&mut self, ui: &mut egui::Ui, editable: bool) {
        let count = self.view.as_ref().map_or(1, |v| v.count);
        ui.spacing_mut().button_padding.x = 3.;
        ui.spacing_mut().interact_size = Vec2::splat(32.);
        ui.vertical_centered(|ui| {
            ui.add_enabled_ui(!self.busy, |ui| {
                ui.vertical_centered(|ui| {
                    for (hint, tab, place) in [
                        ("Komentar", Inspector::Comments, Some(Placement::Note)),
                        ("Bookmark", Inspector::Bookmarks, None),
                        ("Halaman", Inspector::Pages, None),
                        ("Cari teks", Inspector::Search, None),
                    ] {
                        if icons::action(ui, hint, tab, self.right && self.tab == tab, true) {
                            if self.right && self.tab == tab {
                                self.right = false;
                            } else {
                                self.change_tab(tab, place);
                            }
                        }
                    }
                    ui.add_space((ui.available_height() - 306.).max(0.));
                    let old_page = self.page;
                    ui.add(egui::DragValue::new(&mut self.page).range(1..=count));
                    ui.weak(count.to_string());
                    if ui
                        .add_enabled(
                            self.page > 1,
                            egui::Button::new("‹").min_size(Vec2::splat(32.)),
                        )
                        .on_hover_text("Sebelumnya")
                        .clicked()
                    {
                        self.page -= 1;
                    }
                    if ui
                        .add_enabled(
                            self.page < count,
                            egui::Button::new("›").min_size(Vec2::splat(32.)),
                        )
                        .on_hover_text("Berikutnya")
                        .clicked()
                    {
                        self.page += 1;
                    }
                    if old_page != self.page {
                        self.pages.jump = Some(self.page);
                    }
                    ui.separator();
                    if ui
                        .add_sized([32., 32.], egui::Button::new("−"))
                        .on_hover_text("Perkecil")
                        .clicked()
                    {
                        self.zoom = (self.zoom - 0.1).max(0.3);
                    }
                    if ui
                        .small_button(format!("{:.0}%", self.zoom * 100.))
                        .on_hover_text("Pas halaman")
                        .clicked()
                    {
                        self.zoom = 1.;
                    }
                    if ui
                        .add_sized([32., 32.], egui::Button::new("+"))
                        .on_hover_text("Perbesar")
                        .clicked()
                    {
                        self.zoom = (self.zoom + 0.1).min(4.);
                    }
                    if ui
                        .add_enabled(
                            editable && self.pages.layout == Layout::Single,
                            egui::Button::new("90°"),
                        )
                        .on_hover_text("Putar kanan")
                        .clicked()
                    {
                        self.request(Command::Edit(Change::Rotate(90)));
                    }
                });
            });
        });
    }

    fn canvas(&mut self, ui: &mut egui::Ui, dark: bool, wide: bool) {
        let Some(view) = &self.view else { return };
        let count = view.count;
        let loaded_page = view.page;
        let page_size = view.size;
        let read_only = view.read_only.is_some();
        let details = view.detail.as_ref().ok().cloned();
        if !wide {
            let name = self
                .source
                .as_ref()
                .and_then(|path| path.file_name())
                .unwrap_or_default()
                .to_string_lossy();
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{name}{}",
                        if self.dirty() {
                            " · belum disimpan"
                        } else {
                            ""
                        }
                    ))
                    .strong(),
                )
                .truncate(),
            );
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!self.busy, |ui| {
                    if ui
                        .add_enabled(
                            self.page > 1,
                            egui::Button::new("‹").min_size(Vec2::splat(32.)),
                        )
                        .on_hover_text("Halaman sebelumnya")
                        .clicked()
                    {
                        self.page -= 1;
                    }
                    ui.add(
                        egui::DragValue::new(&mut self.page)
                            .range(1..=count)
                            .suffix(format!(" / {count}")),
                    );
                    if ui
                        .add_enabled(
                            self.page < count,
                            egui::Button::new("›").min_size(Vec2::splat(32.)),
                        )
                        .on_hover_text("Halaman berikutnya")
                        .clicked()
                    {
                        self.page += 1;
                    }
                    if ui
                        .add_sized([32., 32.], egui::Button::new("−"))
                        .on_hover_text("Perkecil")
                        .clicked()
                    {
                        self.zoom = (self.zoom - 0.1).max(0.3);
                    }
                    if ui
                        .button(format!("{:.0}%", self.zoom * 100.))
                        .on_hover_text("Pas halaman")
                        .clicked()
                    {
                        self.zoom = 1.;
                    }
                    if ui
                        .add_sized([32., 32.], egui::Button::new("+"))
                        .on_hover_text("Perbesar")
                        .clicked()
                    {
                        self.zoom = (self.zoom + 0.1).min(4.);
                    }
                });
            });
        }
        if self.page != loaded_page && !self.busy {
            self.request(Command::Navigate(self.page));
        }

        let Some(texture) = self.texture.clone() else {
            return;
        };
        let available = ui.available_size();
        let gutter = if wide && available.x > 490. && (self.left || self.right) {
            116.
        } else {
            30.
        };
        let maximum = Vec2::new(
            (available.x - gutter).max(1.0),
            (available.y - 24.0).max(1.0),
        );
        let pixels = texture.size_vec2();
        let fit = (maximum.x / pixels.x).min(maximum.y / pixels.y);
        let size = pixels * (fit * self.zoom);
        let canvas = ThemePalette::from_dark(dark).surface_container;
        egui::Frame::new()
            .fill(canvas)
            .corner_radius(9)
            .show(ui, |ui| {
                ui.set_min_size(available);
                egui::ScrollArea::both()
                    .id_salt(("editor_canvas", loaded_page))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(11.0);
                        ui.vertical_centered(|ui| {
                            let interact = !self.busy
                                && self.leave.is_none()
                                && !read_only
                                && (self.placement.is_some() || self.tab == Inspector::Text);
                            let drawing = !self.busy
                                && !read_only
                                && self.leave.is_none()
                                && (self.marks.ink || self.marks.image.is_some());
                            let response =
                                ui.add(egui::Image::new((texture.id(), size)).sense(if drawing {
                                    egui::Sense::click_and_drag()
                                } else if interact {
                                    egui::Sense::click()
                                } else {
                                    egui::Sense::hover()
                                }));
                            if drawing {
                                self.draw_marks(ui, &response, page_size);
                            }
                            let bounds = response.rect;
                            if self.tab == Inspector::Search
                                && self.searched
                                && let Some(hits) = &details
                            {
                                for hit in hits
                                    .iter()
                                    .filter(|hit| hit["page"].as_u64() == Some(loaded_page as u64))
                                {
                                    for coords in hit["rects"].as_array().into_iter().flatten() {
                                        if let Some(rect) = page_rect(coords, bounds, page_size) {
                                            ui.painter().rect_filled(
                                                rect,
                                                1,
                                                ThemePalette::from_dark(dark)
                                                    .primary
                                                    .gamma_multiply(0.22),
                                            );
                                        }
                                    }
                                }
                            }
                            ui.painter().rect_stroke(
                                bounds,
                                0.0,
                                egui::Stroke::new(1.0_f32, Color32::from_gray(169)),
                                egui::StrokeKind::Outside,
                            );
                            if interact
                                && let Some(position) = response.interact_pointer_pos()
                                && response.clicked()
                            {
                                if self.placement.is_some() {
                                    self.at = Some([
                                        (position.x - bounds.left()) / bounds.width()
                                            * page_size[0],
                                        (position.y - bounds.top()) / bounds.height()
                                            * page_size[1],
                                    ]);
                                } else if let Some(item) = details.as_ref().and_then(|items| {
                                    items.iter().find(|item| {
                                        paragraph_rect(item, bounds, page_size)
                                            .is_some_and(|rect| rect.expand(4.0).contains(position))
                                    })
                                }) {
                                    self.selected = item["paragraph"].as_u64();
                                    self.draft =
                                        item["editor_text"].as_str().unwrap_or_default().into();
                                }
                            }
                            if let Some([x, y]) = self.at {
                                let marker = bounds.left_top()
                                    + Vec2::new(
                                        x / page_size[0] * bounds.width(),
                                        y / page_size[1] * bounds.height(),
                                    );
                                ui.painter().circle_filled(
                                    marker,
                                    4.0,
                                    Color32::from_rgb(195, 54, 49),
                                );
                            } else if let Some(id) = self.selected
                                && self.tab == Inspector::Text
                                && let Some(item) = details.as_ref().and_then(|items| {
                                    items
                                        .iter()
                                        .find(|item| item["paragraph"].as_u64() == Some(id))
                                })
                                && let Some(rect) = paragraph_rect(item, bounds, page_size)
                            {
                                ui.painter().rect_stroke(
                                    rect,
                                    2.0,
                                    egui::Stroke::new(1.5_f32, Color32::from_rgb(194, 70, 54)),
                                    egui::StrokeKind::Outside,
                                );
                            }
                        });
                    });
            });
    }
}

fn paragraph_rect(item: &Value, bounds: Rect, size: [f32; 2]) -> Option<Rect> {
    page_rect(&item["rect"], bounds, size)
}
fn page_rect(coords: &Value, bounds: Rect, size: [f32; 2]) -> Option<Rect> {
    let coordinates = coords.as_array()?;
    let point = |index: usize| -> Option<Pos2> {
        Some(
            bounds.left_top()
                + Vec2::new(
                    coordinates.get(index)?.as_f64()? as f32 * bounds.width() / size[0],
                    coordinates.get(index + 1)?.as_f64()? as f32 * bounds.height() / size[1],
                ),
        )
    };
    Some(Rect::from_two_pos(point(0)?, point(2)?))
}

fn worker(rx: Receiver<(Command, Inspector)>, tx: Sender<Event>, ctx: &egui::Context) {
    let mut session: Option<EditSession> = None;
    while let Ok((command, tab)) = rx.recv() {
        if let Command::Tile(page, thumb, reply) = command {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                session
                    .as_mut()
                    .ok_or("Dokumen belum tersedia.")?
                    .raster(page, if thumb { 136. } else { 1150. })
            }))
            .unwrap_or_else(|_| Err("Pratinjau gagal.".into()));
            let _ = reply.send(result);
            ctx.request_repaint();
            continue;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Command::Open(path, password) = command {
                let mut opened =
                    EditSession::open(&path, (!password.is_empty()).then_some(password.as_str()))?;
                let view = opened.view(tab, true)?;
                session = Some(opened);
                return Ok(Event::View(view, Some(path), None));
            }
            let session = session.as_mut().ok_or("Buka dokumen terlebih dahulu.")?;
            let mut message = None;
            let render = match command {
                Command::Navigate(page) => {
                    session.set_page(page)?;
                    true
                }
                Command::Edit(change) => {
                    session.change(change)?;
                    true
                }
                Command::Inspect => false,
                Command::Search(query) => {
                    if !session.search(&query)? {
                        message = Some("Hasil terbatas. Persempit kata pencarian.".into());
                    }
                    false
                }
                Command::Sign(certificate, password, path) => {
                    session.sign_copy(&certificate, &password, &path)?;
                    message = Some(format!(
                        "Salinan bertanda tangan tersimpan di {}",
                        path.display()
                    ));
                    false
                }
                Command::Export(path) => {
                    session.export(&path)?;
                    message = Some(format!("Ekspor tersimpan di {}", path.display()));
                    false
                }
                Command::Save(path) => {
                    session.save(&path)?;
                    message = Some(format!("Tersimpan di {}", path.display()));
                    false
                }
                Command::Open(..) | Command::Tile(..) => unreachable!(),
            };
            Ok::<_, String>(Event::View(session.view(tab, render)?, None, message))
        }));
        let event = match result {
            Ok(Ok(event)) => event,
            Ok(Err(error)) => Event::Error(error),
            Err(_) => {
                let _ = tx.send(Event::Error(
                    "Editor berhenti saat memproses dokumen. Buka kembali Edit PDF.".into(),
                ));
                ctx.request_repaint();
                return;
            }
        };
        if tx.send(event).is_err() {
            break;
        }
        ctx.request_repaint();
    }
}
