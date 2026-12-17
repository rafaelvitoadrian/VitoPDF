use super::*;

#[derive(Default)]
pub(super) struct Marks {
    pub ink: bool,
    pub strokes: Vec<Vec<[f32; 2]>>,
    pub image: Option<(PathBuf, f32)>,
    pub confirm: bool,
}

impl Editor {
    pub(super) fn exports(&mut self, ui: &mut egui::Ui) {
        ui.label("Word dan Excel mencakup semua halaman. PNG menyimpan halaman aktif.");
        for (label, ext) in [
            ("Microsoft Word", "docx"),
            ("Microsoft Excel", "xlsx"),
            ("Gambar PNG", "png"),
        ] {
            if ui.button(label).clicked() {
                let stem = self
                    .source()
                    .and_then(|p| p.file_stem())
                    .unwrap_or_default()
                    .to_string_lossy();
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(label, &[ext])
                    .set_file_name(format!("{stem}.{ext}"))
                    .save_file()
                {
                    self.request(Command::Export(path.with_extension(ext)));
                }
            }
        }
        ui.weak(
            "Susunan tabel dan font bisa berubah. Gunakan OCR untuk mengekspor teks hasil pindai.",
        );
    }

    pub(super) fn markup(&mut self, ui: &mut egui::Ui, editable: bool) {
        ui.add_enabled_ui(editable, |ui| {
            ui.label("Tandai semua kecocokan di halaman ini.");
            ui.add(
                egui::TextEdit::singleline(&mut self.draft)
                    .hint_text("Kata atau frasa")
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                for (label, kind) in [
                    ("Sorot", "highlight"),
                    ("Garis bawah", "underline"),
                    ("Coret", "strikeout"),
                ] {
                    if ui
                        .add_enabled(!self.draft.trim().is_empty(), egui::Button::new(label))
                        .clicked()
                    {
                        self.request(Command::Edit(Change::Mark(kind, self.draft.trim().into())));
                    }
                }
            });
            ui.separator();
            self.pen(ui, "Gambar bebas");
        });
    }

    fn pen(&mut self, ui: &mut egui::Ui, label: &str) {
        if ui.checkbox(&mut self.marks.ink, label).changed() {
            self.marks.image = None;
        }
        if self.marks.ink {
            ui.label("Gambar pada halaman, lalu terapkan goresan.");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !self.marks.strokes.is_empty(),
                        egui::Button::new("Terapkan"),
                    )
                    .clicked()
                {
                    self.request(Command::Edit(Change::Ink(self.marks.strokes.clone())));
                }
                if ui.button("Bersihkan").clicked() {
                    self.marks.strokes.clear();
                }
            });
        }
    }

    pub(super) fn visual_signature(&mut self, ui: &mut egui::Ui, editable: bool) {
        ui.add_enabled_ui(editable, |ui| {
            ui.strong("Tanda tangan visual");
            self.pen(ui, "Tulis tangan");
            if ui.button("Pilih gambar…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Gambar", &["png", "jpg", "jpeg"])
                    .pick_file()
            {
                match image::image_dimensions(&path) {
                    Ok((w, h)) if w > 0 && h > 0 => {
                        self.marks = Marks {
                            image: Some((path, w as f32 / h as f32)),
                            ..Default::default()
                        };
                    }
                    _ => self.message = Some(("Gambar tidak dapat dibaca.".into(), true)),
                }
            }
            if self.marks.image.is_some() {
                ui.label("Klik halaman untuk menempatkan tanda tangan.");
            }
        });
        ui.separator();
        ui.strong("Sertifikat digital");
    }

    pub(super) fn redact(&mut self, ui: &mut egui::Ui, editable: bool) {
        ui.label("Hapus semua kecocokan teks di seluruh dokumen. Periksa juga bookmark, komentar, dan lampiran sebelum membagikan hasil.");
        if ui
            .add(
                egui::TextEdit::singleline(&mut self.draft)
                    .hint_text("Teks sensitif")
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            self.marks.confirm = false;
        }
        ui.checkbox(
            &mut self.marks.confirm,
            "Hapus permanen saat salinan disimpan",
        );
        if ui
            .add_enabled(
                editable && self.marks.confirm && !self.draft.trim().is_empty(),
                egui::Button::new("Terapkan redaksi"),
            )
            .clicked()
        {
            self.marks.confirm = false;
            self.request(Command::Edit(Change::Redact(self.draft.trim().into())));
        }
    }

    pub(super) fn draw_marks(&mut self, ui: &egui::Ui, response: &egui::Response, size: [f32; 2]) {
        let bounds = response.rect;
        let point = |p: Pos2| {
            [
                (p.x - bounds.left()) / bounds.width() * size[0],
                (p.y - bounds.top()) / bounds.height() * size[1],
            ]
        };
        if self.marks.ink {
            if response.drag_started() {
                self.marks.strokes.push(Vec::new());
            }
            if response.dragged()
                && let Some(p) = response.interact_pointer_pos()
                && let Some(stroke) = self.marks.strokes.last_mut()
            {
                let xy = point(bounds.clamp(p));
                if stroke.last() != Some(&xy) {
                    stroke.push(xy);
                }
            }
            if response.drag_stopped() {
                self.marks.strokes.retain(|s| s.len() > 1);
            }
            let pos = |a: [f32; 2]| {
                bounds.min
                    + Vec2::new(
                        a[0] / size[0] * bounds.width(),
                        a[1] / size[1] * bounds.height(),
                    )
            };
            for stroke in &self.marks.strokes {
                for pair in stroke.windows(2) {
                    ui.painter().line_segment(
                        [pos(pair[0]), pos(pair[1])],
                        egui::Stroke::new(1.5_f32, Color32::BLACK),
                    );
                }
            }
        } else if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
            && let Some((path, ratio)) = self.marks.image.take()
        {
            let [x, y] = point(p);
            let w = 140_f32.min(size[0]).min(size[1] * ratio);
            let h = w / ratio;
            let x = (x - w / 2.).clamp(0., (size[0] - w).max(0.));
            let y = (y - h / 2.).clamp(0., (size[1] - h).max(0.));
            self.request(Command::Edit(Change::Signature(path, [x, y, x + w, y + h])));
        }
    }
}
