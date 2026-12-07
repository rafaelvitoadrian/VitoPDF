use crate::edit_session::{Change, EditSession, Inspector, View};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Vec2};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

enum Command {
    Open(PathBuf, String),
    Navigate(usize),
    Inspect,
    Edit(Change),
    Save(PathBuf),
}

enum Event {
    View(View, Option<PathBuf>, Option<String>),
    Error(String),
}

enum Leave {
    Home,
    Close,
    Open(PathBuf, String),
}

pub enum EditorAction {
    Home,
    OutputSettings,
}

#[derive(Clone, Copy, PartialEq)]
enum Placement {
    Text,
    Note,
}

pub struct Editor {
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
}

impl Editor {
    pub fn new(ctx: &egui::Context, source: Option<PathBuf>) -> Self {
        let (commands, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let worker_ctx = ctx.clone();
        std::thread::spawn(move || worker(rx, tx, &worker_ctx));
        let mut editor = Self {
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
        };
        if let Some(path) = source {
            editor.request(Command::Open(path, String::new()));
        }
        editor
    }

    fn request(&mut self, command: Command) {
        if self.busy {
            return;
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
                    self.source = Some(path);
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
                    self.selected = None;
                    self.at = None;
                }
                if let Some(message) = message {
                    self.message = Some((message, false));
                }
                self.page = view.page;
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
        let refresh = tab != self.tab;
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
    ) -> Option<EditorAction> {
        self.receive(ctx);
        let mut action = None;
        if ctx.input(|input| input.viewport().close_requested()) && (self.dirty() || self.busy) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.busy {
                self.leave = Some(Leave::Close);
            }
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

        let compact_header = ctx.available_rect().width() < 670.0;
        let header = if compact_header { 86.0 } else { 48.0 }
            + if self.message.is_some() { 22.0 } else { 0.0 };
        egui::TopBottomPanel::top("editor_header")
            .exact_height(header)
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.window_fill)
                    .inner_margin(egui::Margin::symmetric(14, 9)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    self.navigation(ui, output_dir, &mut action);
                    if !compact_header {
                        ui.add_space(6.0);
                        self.save_buttons(ui, output_dir, can_edit);
                    }
                });
                if compact_header {
                    ui.horizontal(|ui| self.save_buttons(ui, output_dir, can_edit));
                }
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
            let wide = ctx.available_rect().width() >= 900.0;
            if wide {
                egui::SidePanel::left("editor_tools")
                    .exact_width(205.0)
                    .resizable(false)
                    .show(ctx, |ui| self.tools(ui, can_edit));
                egui::SidePanel::right("editor_properties")
                    .exact_width(270.0)
                    .resizable(false)
                    .show(ctx, |ui| self.properties(ui, can_edit));
            }
            egui::CentralPanel::default().show(ctx, |ui| {
                if !wide {
                    ui.collapsing("Alat edit", |ui| self.tool_buttons(ui, can_edit));
                    ui.collapsing("Properti", |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("editor_compact_inspector")
                            .max_height(180.0)
                            .show(ui, |ui| self.inspector(ui, can_edit));
                    });
                }
                self.canvas(ui, dark);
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
        action
    }

    fn navigation(
        &mut self,
        ui: &mut egui::Ui,
        output_dir: &Path,
        action: &mut Option<EditorAction>,
    ) {
        ui.add_enabled_ui(!self.busy && self.leave.is_none(), |ui| {
            if ui.button("‹ Beranda").clicked() {
                if self.dirty() {
                    self.leave = Some(Leave::Home);
                } else {
                    *action = Some(EditorAction::Home);
                }
            }
            ui.menu_button("Buka PDF", |ui| {
                if ui.button("Pilih PDF…").clicked() {
                    self.pick_pdf(output_dir);
                    ui.close_menu();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.password)
                        .password(true)
                        .hint_text("Kata sandi opsional"),
                );
            });
            if ui.button("Folder hasil").clicked() {
                *action = Some(EditorAction::OutputSettings);
            }
        });
    }

    fn save_buttons(&mut self, ui: &mut egui::Ui, output_dir: &Path, editable: bool) {
        let enabled = editable && !self.busy && self.leave.is_none();
        let normal = &ui.visuals().widgets.inactive;
        let (text, fill) = if enabled {
            (Color32::WHITE, Color32::from_rgb(172, 47, 43))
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
        egui::ScrollArea::vertical()
            .id_salt("edit_tools_scroll")
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading("Edit PDF");
                ui.separator();
                self.tool_buttons(ui, editable);
                if let Some(view) = &self.view {
                    let count = view.count;
                    ui.add_space(12.0);
                    ui.strong("Halaman");
                    egui::ScrollArea::vertical()
                        .id_salt("editor_page_list")
                        .max_height(210.0)
                        .show_rows(ui, 30.0, count, |ui, rows| {
                            for row in rows {
                                let page = row + 1;
                                let active = self.page == page;
                                let label =
                                    RichText::new(format!("Halaman {page}")).color(if active {
                                        Color32::WHITE
                                    } else {
                                        ui.visuals().text_color()
                                    });
                                if ui
                                    .add_enabled(
                                        !self.busy,
                                        egui::Button::new(label).selected(active),
                                    )
                                    .clicked()
                                {
                                    self.page = page;
                                }
                            }
                        });
                }
            });
    }

    fn tool_buttons(&mut self, ui: &mut egui::Ui, editable: bool) {
        ui.add_enabled_ui(!self.busy && self.leave.is_none(), |ui| {
            for (label, tab, place) in [
                ("Atur halaman", Inspector::Pages, None),
                ("Edit teks", Inspector::Text, None),
                ("Tambah teks", Inspector::Text, Some(Placement::Text)),
                ("Komentar", Inspector::Comments, Some(Placement::Note)),
                ("Isi formulir", Inspector::Forms, None),
            ] {
                let selected = self.tab == tab && self.placement == place;
                let label = if selected {
                    RichText::new(label).color(Color32::WHITE)
                } else {
                    RichText::new(label)
                };
                if ui
                    .add(egui::Button::new(label).selected(selected))
                    .clicked()
                {
                    self.change_tab(tab, place);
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
                ui.heading("Properti");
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

    fn canvas(&mut self, ui: &mut egui::Ui, dark: bool) {
        let Some(view) = &self.view else { return };
        let count = view.count;
        let loaded_page = view.page;
        let page_size = view.size;
        let read_only = view.read_only.is_some();
        let details = view.detail.as_ref().ok().cloned();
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
                    .add_enabled(self.page > 1, egui::Button::new("‹"))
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
                    .add_enabled(self.page < count, egui::Button::new("›"))
                    .on_hover_text("Halaman berikutnya")
                    .clicked()
                {
                    self.page += 1;
                }
                ui.add(
                    egui::Slider::new(&mut self.zoom, 0.65..=2.0)
                        .text("Zoom")
                        .show_value(false),
                );
                if ui.button("Pas halaman").clicked() {
                    self.zoom = 1.0;
                }
            });
        });
        if self.page != loaded_page && !self.busy {
            self.request(Command::Navigate(self.page));
        }

        let Some(texture) = &self.texture else { return };
        let available = ui.available_size();
        let maximum = Vec2::new((available.x - 30.0).max(1.0), (available.y - 24.0).max(1.0));
        let pixels = texture.size_vec2();
        let fit = (maximum.x / pixels.x).min(maximum.y / pixels.y);
        let size = pixels * (fit * self.zoom);
        let canvas = if dark {
            Color32::from_rgb(27, 30, 37)
        } else {
            Color32::from_rgb(239, 233, 229)
        };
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
                            let response =
                                ui.add(egui::Image::new((texture.id(), size)).sense(if interact {
                                    egui::Sense::click()
                                } else {
                                    egui::Sense::hover()
                                }));
                            let bounds = response.rect;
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
    let coordinates = item["rect"].as_array()?;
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
                Command::Save(path) => {
                    session.save(&path)?;
                    message = Some(format!("Tersimpan di {}", path.display()));
                    false
                }
                Command::Open(..) => unreachable!(),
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
