use crate::pdf_ops::{
    self, ImagePageSize, OutputFileItem, PageNumberFormat, PageNumberOptions, PagePreview, PdfInfo,
    PdfMetadata, Position, SplitMode, WatermarkOptions, WatermarkPlacement, MAX_FILE_SIZE_BYTES,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::SystemTime;

const BRAND_RED: Color32 = Color32::from_rgb(229, 50, 45);
const SAFE_GREEN: Color32 = Color32::from_rgb(38, 150, 86);
const ACCENT_BLUE: Color32 = Color32::from_rgb(43, 124, 233);
const ACCENT_PURPLE: Color32 = Color32::from_rgb(124, 77, 255);
const SOURCE_PALETTE: [Color32; 6] = [
    Color32::from_rgb(229, 50, 45),
    Color32::from_rgb(43, 124, 233),
    Color32::from_rgb(46, 158, 91),
    Color32::from_rgb(124, 77, 255),
    Color32::from_rgb(235, 130, 30),
    Color32::from_rgb(0, 151, 167),
];

#[derive(Clone, Copy)]
struct ThemePalette {
    primary: Color32,
    primary_btn: Color32,
    on_primary_btn: Color32,
    primary_container: Color32,
    on_primary_container: Color32,
    secondary: Color32,
    on_secondary: Color32,
    secondary_container: Color32,
    on_secondary_container: Color32,
    surface: Color32,
    surface_container_lowest: Color32,
    surface_container_low: Color32,
    surface_container: Color32,
    surface_container_high: Color32,
    on_surface: Color32,
    on_surface_variant: Color32,
    outline: Color32,
    outline_variant: Color32,
    error_container: Color32,
    on_error_container: Color32,
}

impl ThemePalette {
    fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                primary: Color32::from_rgb(240, 82, 77),
                primary_btn: Color32::from_rgb(201, 36, 32),
                on_primary_btn: Color32::WHITE,
                primary_container: Color32::from_rgb(59, 21, 22),
                on_primary_container: Color32::from_rgb(255, 218, 214),
                secondary: Color32::from_rgb(56, 178, 108),
                on_secondary: Color32::from_rgb(5, 32, 16),
                secondary_container: Color32::from_rgb(17, 51, 32),
                on_secondary_container: Color32::from_rgb(167, 243, 198),
                surface: Color32::from_rgb(14, 17, 24),
                surface_container_lowest: Color32::from_rgb(22, 27, 38),
                surface_container_low: Color32::from_rgb(18, 22, 32),
                surface_container: Color32::from_rgb(28, 34, 48),
                surface_container_high: Color32::from_rgb(35, 42, 59),
                on_surface: Color32::from_rgb(241, 245, 249),
                on_surface_variant: Color32::from_rgb(148, 163, 184),
                outline: Color32::from_rgb(71, 85, 105),
                outline_variant: Color32::from_rgb(38, 46, 62),
                error_container: Color32::from_rgb(59, 21, 22),
                on_error_container: Color32::from_rgb(255, 218, 214),
            }
        } else {
            Self {
                primary: Color32::from_rgb(201, 36, 32),
                primary_btn: Color32::from_rgb(201, 36, 32),
                on_primary_btn: Color32::WHITE,
                primary_container: Color32::from_rgb(253, 236, 236),
                on_primary_container: Color32::from_rgb(139, 17, 14),
                secondary: Color32::from_rgb(31, 122, 70),
                on_secondary: Color32::WHITE,
                secondary_container: Color32::from_rgb(232, 247, 238),
                on_secondary_container: Color32::from_rgb(19, 82, 46),
                surface: Color32::from_rgb(245, 247, 251),
                surface_container_lowest: Color32::WHITE,
                surface_container_low: Color32::from_rgb(249, 250, 253),
                surface_container: Color32::from_rgb(240, 243, 249),
                surface_container_high: Color32::from_rgb(230, 235, 243),
                on_surface: Color32::from_rgb(17, 24, 39),
                on_surface_variant: Color32::from_rgb(82, 96, 117),
                outline: Color32::from_rgb(148, 163, 184),
                outline_variant: Color32::from_rgb(225, 230, 239),
                error_container: Color32::from_rgb(253, 236, 236),
                on_error_container: Color32::from_rgb(139, 17, 14),
            }
        }
    }

    fn subtle_bg(&self, dark: bool) -> Color32 {
        if dark {
            self.surface_container
        } else {
            self.surface_container_low
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Merge,
    Split,
    RemovePages,
    ExtractPages,
    ReorderPages,
    Rotate,
    Compress,
    PageNumbers,
    Watermark,
    ImagesToPdf,
    Unlock,
    InfoMetadata,
}

impl Tool {
    pub const ALL: [Tool; 12] = [
        Tool::Merge,
        Tool::Split,
        Tool::Compress,
        Tool::RemovePages,
        Tool::ExtractPages,
        Tool::ReorderPages,
        Tool::Rotate,
        Tool::PageNumbers,
        Tool::Watermark,
        Tool::ImagesToPdf,
        Tool::Unlock,
        Tool::InfoMetadata,
    ];

    pub fn title(&self) -> &'static str {
        match self {
            Tool::Merge => "Gabung PDF",
            Tool::Split => "Pisah PDF",
            Tool::Compress => "Kompres PDF",
            Tool::RemovePages => "Hapus Halaman",
            Tool::ExtractPages => "Ekstrak Halaman",
            Tool::ReorderPages => "Atur Urutan",
            Tool::Rotate => "Putar PDF",
            Tool::PageNumbers => "Nomor Halaman",
            Tool::Watermark => "Watermark Teks",
            Tool::ImagesToPdf => "Gambar ke PDF",
            Tool::Unlock => "Buka Password",
            Tool::InfoMetadata => "Info & Metadata",
        }
    }

    pub fn badge(&self) -> &'static str {
        match self {
            Tool::Merge => "MERGE",
            Tool::Split => "SPLIT",
            Tool::Compress => "OPT",
            Tool::RemovePages => "DEL",
            Tool::ExtractPages => "EXT",
            Tool::ReorderPages => "SORT",
            Tool::Rotate => "ROT",
            Tool::PageNumbers => "123",
            Tool::Watermark => "WM",
            Tool::ImagesToPdf => "IMG",
            Tool::Unlock => "KEY",
            Tool::InfoMetadata => "INFO",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Tool::Merge => "Gabungkan beberapa file PDF menjadi satu dokumen secara berurutan.",
            Tool::Split => "Pisahkan satu PDF menjadi beberapa file berdasarkan rentang atau jumlah halaman.",
            Tool::Compress => "Kecilkan ukuran file PDF dengan kompresi stream & pembersihan objek.",
            Tool::RemovePages => "Hapus halaman tertentu yang tidak diperlukan dari dokumen PDF.",
            Tool::ExtractPages => "Ambil halaman tertentu dan simpan menjadi file PDF baru.",
            Tool::ReorderPages => "Susun ulang urutan halaman sesuai keinginan atau balik seluruh urutan.",
            Tool::Rotate => "Putar halaman PDF 90°, 180°, atau 270° untuk semua atau sebagian halaman.",
            Tool::PageNumbers => "Tambahkan penomoran halaman otomatis dengan posisi & format kustom.",
            Tool::Watermark => "Tambahkan teks watermark transparan pada setiap halaman PDF.",
            Tool::ImagesToPdf => "Konversi gambar JPG, PNG, BMP, atau WebP menjadi satu file PDF.",
            Tool::Unlock => "Hapus proteksi password dari PDF yang terkunci (dengan password benar).",
            Tool::InfoMetadata => "Lihat informasi detail PDF dan ubah Judul, Penulis, Subjek, serta Kata Kunci.",
        }
    }

    pub fn accent_color(&self) -> Color32 {
        match self {
            Tool::Merge | Tool::Split | Tool::RemovePages => Color32::from_rgb(229, 50, 45),
            Tool::ExtractPages | Tool::ReorderPages => Color32::from_rgb(217, 70, 95),
            Tool::Compress => Color32::from_rgb(46, 158, 91),
            Tool::Rotate | Tool::PageNumbers => Color32::from_rgb(43, 124, 233),
            Tool::Watermark => Color32::from_rgb(124, 77, 255),
            Tool::ImagesToPdf => Color32::from_rgb(235, 130, 30),
            Tool::Unlock => Color32::from_rgb(0, 151, 167),
            Tool::InfoMetadata => Color32::from_rgb(84, 110, 122),
        }
    }

    pub fn display_accent(&self, dark_mode: bool) -> Color32 {
        if !dark_mode {
            return self.accent_color();
        }
        match self {
            Tool::Merge | Tool::Split | Tool::RemovePages => Color32::from_rgb(248, 113, 113),
            Tool::ExtractPages | Tool::ReorderPages => Color32::from_rgb(244, 114, 142),
            Tool::Compress => Color32::from_rgb(74, 222, 128),
            Tool::Rotate | Tool::PageNumbers => Color32::from_rgb(96, 165, 250),
            Tool::Watermark => Color32::from_rgb(167, 139, 250),
            Tool::ImagesToPdf => Color32::from_rgb(251, 146, 60),
            Tool::Unlock => Color32::from_rgb(34, 211, 238),
            Tool::InfoMetadata => Color32::from_rgb(203, 213, 225),
        }
    }

    pub fn is_multi_file(&self) -> bool {
        matches!(self, Tool::Merge | Tool::ImagesToPdf)
    }

    pub fn accepts_images(&self) -> bool {
        matches!(self, Tool::ImagesToPdf)
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug.to_ascii_lowercase().as_str() {
            "merge" | "gabung" => Some(Tool::Merge),
            "split" | "pisah" => Some(Tool::Split),
            "compress" | "kompres" => Some(Tool::Compress),
            "remove" | "hapus" => Some(Tool::RemovePages),
            "extract" | "ekstrak" => Some(Tool::ExtractPages),
            "reorder" | "urutan" => Some(Tool::ReorderPages),
            "rotate" | "putar" => Some(Tool::Rotate),
            "numbers" | "nomor" => Some(Tool::PageNumbers),
            "watermark" => Some(Tool::Watermark),
            "images" | "gambar" => Some(Tool::ImagesToPdf),
            "unlock" | "password" => Some(Tool::Unlock),
            "info" | "metadata" => Some(Tool::InfoMetadata),
            _ => None,
        }
    }
}

struct FileEntry {
    path: PathBuf,
    size_bytes: u64,
    page_count: Option<usize>,
    is_encrypted: bool,
    pdf_version: Option<String>,
    pages: Vec<PagePreview>,
    image_thumb: Option<(egui::TextureHandle, u32, u32)>,
}

impl FileEntry {
    fn from_path(path: PathBuf, inspect_pdf: bool, ctx: &egui::Context) -> Self {
        let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if inspect_pdf {
            let info = pdf_ops::get_pdf_info(&path).ok();
            let pages = pdf_ops::get_pdf_page_previews(&path).unwrap_or_default();
            let page_count = info.as_ref().map(|i| i.page_count).or_else(|| {
                if pages.is_empty() {
                    None
                } else {
                    Some(pages.len())
                }
            });
            Self {
                path,
                size_bytes,
                page_count,
                is_encrypted: info.as_ref().map(|i| i.is_encrypted).unwrap_or(false),
                pdf_version: info.map(|i| i.version),
                pages,
                image_thumb: None,
            }
        } else {
            let image_thumb = load_image_thumbnail(&path, ctx);
            Self {
                path,
                size_bytes,
                page_count: None,
                is_encrypted: false,
                pdf_version: None,
                pages: Vec::new(),
                image_thumb,
            }
        }
    }

    fn file_name(&self) -> String {
        self.path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string()
    }
}

fn load_image_thumbnail(path: &Path, ctx: &egui::Context) -> Option<(egui::TextureHandle, u32, u32)> {
    let img = image::open(path).ok()?;
    let orig_w = img.width();
    let orig_h = img.height();
    let thumb = img.thumbnail(240, 240).to_rgba8();
    let (tw, th) = thumb.dimensions();
    let color_img = egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], thumb.as_raw());
    let tex_name = format!("thumb_{}", path.display());
    let handle = ctx.load_texture(tex_name, color_img, egui::TextureOptions::LINEAR);
    Some((handle, orig_w, orig_h))
}

#[derive(Debug, Clone)]
enum JobStatus {
    Idle,
    Running(String),
    Success {
        message: String,
        open_target: PathBuf,
        is_dir: bool,
    },
    Error(String),
}

enum WorkerResult {
    Success {
        message: String,
        open_target: PathBuf,
        is_dir: bool,
    },
    Error(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SplitModeChoice {
    ByRanges,
    EveryN,
    EveryPage,
}

pub struct VitoPdfApp {
    dark_mode: bool,
    active_tool: Option<Tool>,
    show_output_folder: bool,
    output_dir: PathBuf,
    output_files: Vec<OutputFileItem>,
    output_folder_msg: Option<String>,
    confirm_clear_all: bool,
    files: Vec<FileEntry>,
    status: JobStatus,
    worker_rx: Option<Receiver<WorkerResult>>,

    // Tool-specific options
    split_choice: SplitModeChoice,
    split_ranges: String,
    split_every_n: u32,

    remove_spec: String,
    extract_spec: String,
    reorder_spec: String,

    rotate_angle: i64,
    rotate_pages: String,

    page_num_opts: PageNumberOptions,
    watermark_opts: WatermarkOptions,

    image_page_size: ImagePageSize,
    image_margin: f32,

    unlock_password: String,

    info_loaded: Option<PdfInfo>,
    meta_edit: PdfMetadata,
}

impl Default for VitoPdfApp {
    fn default() -> Self {
        let output_dir = pdf_ops::default_output_dir();
        let output_files = pdf_ops::list_output_files(&output_dir);
        Self {
            dark_mode: false,
            active_tool: None,
            show_output_folder: false,
            output_dir,
            output_files,
            output_folder_msg: None,
            confirm_clear_all: false,
            files: Vec::new(),
            status: JobStatus::Idle,
            worker_rx: None,

            split_choice: SplitModeChoice::ByRanges,
            split_ranges: "1-2, 3-end".to_string(),
            split_every_n: 2,

            remove_spec: "1".to_string(),
            extract_spec: "1-2".to_string(),
            reorder_spec: "1-end".to_string(),

            rotate_angle: 90,
            rotate_pages: String::new(),

            page_num_opts: PageNumberOptions::default(),
            watermark_opts: WatermarkOptions::default(),

            image_page_size: ImagePageSize::A4Portrait,
            image_margin: 18.0,

            unlock_password: String::new(),

            info_loaded: None,
            meta_edit: PdfMetadata::default(),
        }
    }
}

impl VitoPdfApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let mut app = Self::default();
        app.apply_cli_args(&cc.egui_ctx);
        app.apply_theme(&cc.egui_ctx);
        app
    }

    fn apply_cli_args(&mut self, ctx: &egui::Context) {
        let mut args = std::env::args().skip(1);
        let mut initial_files = Vec::new();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--dark" => self.dark_mode = true,
                "--output" => self.open_output_folder_view(),
                "--tool" => {
                    if let Some(name) = args.next() {
                        if let Some(tool) = Tool::from_slug(&name) {
                            self.select_tool(tool);
                        }
                    }
                }
                other if !other.starts_with('-') => {
                    let path = PathBuf::from(other);
                    if path.is_file() {
                        initial_files.push(path);
                    }
                }
                _ => {}
            }
        }
        if !initial_files.is_empty() {
            if self.active_tool.is_none() {
                self.select_tool(Tool::Merge);
            }
            self.add_paths(initial_files, ctx);
        }
    }

    fn palette(&self) -> ThemePalette {
        ThemePalette::from_dark(self.dark_mode)
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = if self.dark_mode {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        visuals.panel_fill = p.surface;
        visuals.window_fill = p.surface_container_lowest;
        visuals.window_stroke = Stroke::new(1.0_f32, p.outline_variant);
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.faint_bg_color = p.subtle_bg(self.dark_mode);
        visuals.extreme_bg_color = p.subtle_bg(self.dark_mode);
        visuals.override_text_color = Some(p.on_surface);

        visuals.widgets.noninteractive.bg_fill = p.surface_container_lowest;
        visuals.widgets.noninteractive.weak_bg_fill = p.subtle_bg(self.dark_mode);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface_variant);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

        visuals.widgets.inactive.bg_fill = p.subtle_bg(self.dark_mode);
        visuals.widgets.inactive.weak_bg_fill = p.subtle_bg(self.dark_mode);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

        visuals.widgets.hovered.bg_fill = if self.dark_mode {
            p.surface_container_high
        } else {
            p.surface_container
        };
        visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.outline);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

        visuals.widgets.active.bg_fill = p.surface_container_high;
        visuals.widgets.active.weak_bg_fill = p.surface_container_high;
        visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.primary);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
        visuals.widgets.active.corner_radius = CornerRadius::same(8);

        visuals.widgets.open.bg_fill = p.surface_container;
        visuals.widgets.open.weak_bg_fill = p.surface_container;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.outline);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
        visuals.widgets.open.corner_radius = CornerRadius::same(8);

        visuals.selection.bg_fill = p.primary_btn;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

        ctx.set_visuals(visuals);

        ctx.style_mut(|style| {
            style.spacing.button_padding = Vec2::new(12.0, 6.0);
            style.spacing.item_spacing = Vec2::new(8.0, 8.0);
            style.spacing.interact_size.y = 30.0;
            style.text_styles.insert(
                egui::TextStyle::Heading,
                font_bold(19.0),
            );
            style.text_styles.insert(
                egui::TextStyle::Body,
                FontId::proportional(13.5),
            );
            style.text_styles.insert(
                egui::TextStyle::Button,
                font_semibold(13.0),
            );
            style.text_styles.insert(
                egui::TextStyle::Small,
                FontId::proportional(11.5),
            );
            style.text_styles.insert(
                egui::TextStyle::Monospace,
                FontId::monospace(12.0),
            );
        });
    }

    fn select_tool(&mut self, tool: Tool) {
        self.active_tool = Some(tool);
        self.show_output_folder = false;
        self.confirm_clear_all = false;
        self.files.clear();
        self.status = JobStatus::Idle;
        self.info_loaded = None;
        self.meta_edit = PdfMetadata::default();
        self.unlock_password.clear();
    }

    fn go_home(&mut self) {
        if matches!(self.status, JobStatus::Running(_)) {
            return;
        }
        self.active_tool = None;
        self.show_output_folder = false;
        self.confirm_clear_all = false;
        self.files.clear();
        self.status = JobStatus::Idle;
        self.info_loaded = None;
    }

    fn refresh_output_files(&mut self) {
        self.output_files = pdf_ops::list_output_files(&self.output_dir);
    }

    fn open_output_folder_view(&mut self) {
        if matches!(self.status, JobStatus::Running(_)) {
            return;
        }
        self.refresh_output_files();
        self.output_folder_msg = None;
        self.confirm_clear_all = false;
        self.show_output_folder = true;
    }

    fn add_paths(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        let Some(tool) = self.active_tool else {
            return;
        };
        let is_img = tool.accepts_images();
        let filtered: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| {
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                if is_img {
                    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp" | "webp")
                } else {
                    ext == "pdf"
                }
            })
            .collect();

        if filtered.is_empty() {
            return;
        }

        let mut valid_paths = Vec::new();
        let mut rejected_msgs = Vec::new();
        for p in filtered {
            match pdf_ops::validate_input_file_size(&p) {
                Ok(_) => valid_paths.push(p),
                Err(e) => rejected_msgs.push(e),
            }
        }

        if !rejected_msgs.is_empty() {
            self.status = JobStatus::Error(rejected_msgs.join("\n"));
        }

        if valid_paths.is_empty() {
            return;
        }

        if !tool.is_multi_file() {
            self.files.clear();
            let first = valid_paths.into_iter().next().unwrap();
            let entry = FileEntry::from_path(first.clone(), !is_img, ctx);
            let max_p = entry.pages.len() as u32;
            self.files.push(entry);

            // Auto-adjust sensible defaults for single-file page tools
            if max_p > 0 {
                if tool == Tool::Split {
                    let mid = (max_p / 2).max(1);
                    if max_p > 1 {
                        self.split_ranges = format!("1-{mid}, {}-end", mid + 1);
                    } else {
                        self.split_ranges = "1".to_string();
                    }
                } else if tool == Tool::ReorderPages {
                    self.reorder_spec = format!("1-{max_p}");
                } else if tool == Tool::ExtractPages {
                    self.extract_spec = if max_p >= 2 {
                        "1-2".to_string()
                    } else {
                        "1".to_string()
                    };
                } else if tool == Tool::RemovePages {
                    self.remove_spec = "1".to_string();
                }
            }

            if tool == Tool::InfoMetadata {
                match pdf_ops::get_pdf_info(&first) {
                    Ok(info) => {
                        self.meta_edit = info.metadata.clone();
                        self.info_loaded = Some(info);
                        if rejected_msgs.is_empty() {
                            self.status = JobStatus::Idle;
                        }
                    }
                    Err(e) => {
                        self.info_loaded = None;
                        self.status = JobStatus::Error(e);
                    }
                }
            }
        } else {
            for p in valid_paths {
                self.files.push(FileEntry::from_path(p, !is_img, ctx));
            }
        }
    }

    fn pick_files(&mut self, ctx: &egui::Context) {
        let Some(tool) = self.active_tool else {
            return;
        };
        let dialog = if tool.accepts_images() {
            rfd::FileDialog::new()
                .set_title("Pilih File Gambar (Maks. 5 MB/file)")
                .add_filter("Gambar", &["jpg", "jpeg", "png", "bmp", "webp"])
        } else {
            rfd::FileDialog::new()
                .set_title("Pilih File PDF (Maks. 5 MB/file)")
                .add_filter("PDF", &["pdf"])
        };

        if tool.is_multi_file() {
            if let Some(paths) = dialog.pick_files() {
                self.add_paths(paths, ctx);
            }
        } else if let Some(path) = dialog.pick_file() {
            self.add_paths(vec![path], ctx);
        }
    }

    fn spawn_job<F>(&mut self, label: &str, ctx: egui::Context, job: F)
    where
        F: FnOnce() -> WorkerResult + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.status = JobStatus::Running(label.to_string());
        std::thread::spawn(move || {
            let res = job();
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    fn poll_worker(&mut self) {
        if let Some(rx) = &self.worker_rx {
            if let Ok(result) = rx.try_recv() {
                self.worker_rx = None;
                self.status = match result {
                    WorkerResult::Success {
                        message,
                        open_target,
                        is_dir,
                    } => JobStatus::Success {
                        message,
                        open_target,
                        is_dir,
                    },
                    WorkerResult::Error(e) => JobStatus::Error(e),
                };
                self.refresh_output_files();
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        if self.active_tool.is_none()
            || self.show_output_folder
            || matches!(self.status, JobStatus::Running(_))
        {
            return;
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_paths(dropped, ctx);
        }
    }

    fn make_output_path(&self, suffix: &str) -> PathBuf {
        let stem = self
            .files
            .first()
            .and_then(|f| f.path.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("dokumen");
        pdf_ops::build_unique_output_path(&self.output_dir, stem, suffix)
    }

    fn execute_active_tool(&mut self, ctx: egui::Context) {
        let Some(tool) = self.active_tool else {
            return;
        };
        if self.files.is_empty() {
            self.status = JobStatus::Error("Silakan pilih file terlebih dahulu.".to_string());
            return;
        }

        match tool {
            Tool::Merge => {
                if self.files.len() < 2 {
                    self.status =
                        JobStatus::Error("Pilih minimal 2 file PDF untuk digabungkan.".to_string());
                    return;
                }
                let out = self.make_output_path("merged");
                let inputs: Vec<PathBuf> = self.files.iter().map(|f| f.path.clone()).collect();
                self.spawn_job("Menggabungkan PDF...", ctx, move || {
                    match pdf_ops::merge_pdfs(&inputs, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::Split => {
                let out_dir = self.output_dir.clone();
                let input = self.files[0].path.clone();
                let mode = match self.split_choice {
                    SplitModeChoice::ByRanges => SplitMode::ByRanges(self.split_ranges.clone()),
                    SplitModeChoice::EveryN => SplitMode::EveryNPages(self.split_every_n),
                    SplitModeChoice::EveryPage => SplitMode::EveryPage,
                };
                self.spawn_job("Memisahkan PDF...", ctx, move || {
                    match pdf_ops::split_pdf(&input, &mode, &out_dir) {
                        Ok((_, message)) => WorkerResult::Success {
                            message,
                            open_target: out_dir,
                            is_dir: true,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::RemovePages => {
                let out = self.make_output_path("removed");
                let input = self.files[0].path.clone();
                let spec = self.remove_spec.clone();
                self.spawn_job("Menghapus halaman...", ctx, move || {
                    match pdf_ops::remove_pages(&input, &spec, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::ExtractPages => {
                let out = self.make_output_path("extracted");
                let input = self.files[0].path.clone();
                let spec = self.extract_spec.clone();
                self.spawn_job("Mengekstrak halaman...", ctx, move || {
                    match pdf_ops::extract_or_reorder_pages(&input, &spec, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::ReorderPages => {
                let out = self.make_output_path("reordered");
                let input = self.files[0].path.clone();
                let spec = self.reorder_spec.clone();
                self.spawn_job("Mengatur urutan halaman...", ctx, move || {
                    match pdf_ops::extract_or_reorder_pages(&input, &spec, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::Rotate => {
                let out = self.make_output_path("rotated");
                let input = self.files[0].path.clone();
                let angle = self.rotate_angle;
                let pages = self.rotate_pages.clone();
                self.spawn_job("Memutar halaman PDF...", ctx, move || {
                    let opt_spec = if pages.trim().is_empty() {
                        None
                    } else {
                        Some(pages.as_str())
                    };
                    match pdf_ops::rotate_pdf(&input, angle, opt_spec, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::Compress => {
                let out = self.make_output_path("compressed");
                let input = self.files[0].path.clone();
                self.spawn_job("Mengompres PDF...", ctx, move || {
                    match pdf_ops::compress_pdf(&input, &out) {
                        Ok(rep) => {
                            let pct = rep.saved_percent();
                            let message = format!(
                                "Selesai ({} halaman): {} -> {} ({:+.1}%) disimpan ke {}",
                                rep.page_count,
                                pdf_ops::format_bytes(rep.original_bytes),
                                pdf_ops::format_bytes(rep.compressed_bytes),
                                -pct,
                                out.display()
                            );
                            WorkerResult::Success {
                                message,
                                open_target: out,
                                is_dir: false,
                            }
                        }
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::PageNumbers => {
                let out = self.make_output_path("numbered");
                let input = self.files[0].path.clone();
                let opts = self.page_num_opts.clone();
                self.spawn_job("Menambahkan nomor halaman...", ctx, move || {
                    match pdf_ops::add_page_numbers(&input, &opts, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::Watermark => {
                let out = self.make_output_path("watermark");
                let input = self.files[0].path.clone();
                let opts = self.watermark_opts.clone();
                self.spawn_job("Menambahkan watermark...", ctx, move || {
                    match pdf_ops::add_watermark(&input, &opts, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::ImagesToPdf => {
                let out = pdf_ops::build_unique_output_path(&self.output_dir, "images", "to_pdf");
                let inputs: Vec<PathBuf> = self.files.iter().map(|f| f.path.clone()).collect();
                let page_size = self.image_page_size;
                let margin = self.image_margin;
                self.spawn_job("Mengonversi gambar ke PDF...", ctx, move || {
                    match pdf_ops::images_to_pdf(&inputs, page_size, margin, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::Unlock => {
                let out = self.make_output_path("unlocked");
                let input = self.files[0].path.clone();
                let pass = self.unlock_password.clone();
                self.spawn_job("Membuka password PDF...", ctx, move || {
                    match pdf_ops::unlock_pdf(&input, &pass, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
            Tool::InfoMetadata => {
                let out = self.make_output_path("metadata");
                let input = self.files[0].path.clone();
                let meta = self.meta_edit.clone();
                self.spawn_job("Menyimpan metadata PDF...", ctx, move || {
                    match pdf_ops::update_metadata(&input, &meta, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    }
                });
            }
        }
    }

    fn execute_reverse_pages(&mut self, ctx: egui::Context) {
        if self.files.is_empty() {
            self.status = JobStatus::Error("Silakan pilih file PDF terlebih dahulu.".to_string());
            return;
        }
        let out = self.make_output_path("reversed");
        let input = self.files[0].path.clone();
        self.spawn_job("Membalik urutan halaman...", ctx, move || {
            match pdf_ops::reverse_pages(&input, &out) {
                Ok(message) => WorkerResult::Success {
                    message,
                    open_target: out,
                    is_dir: false,
                },
                Err(e) => WorkerResult::Error(e),
            }
        });
    }
}

impl eframe::App for VitoPdfApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        self.handle_dropped_files(ctx);

        let p = self.palette();
        let is_running = matches!(self.status, JobStatus::Running(_));

        egui::TopBottomPanel::top("top_bar")
            .exact_height(64.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(p.surface_container_lowest)
                    .inner_margin(egui::Margin::ZERO)
                    .stroke(Stroke::NONE),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(panel_rect.left(), panel_rect.bottom() - 0.5),
                        Pos2::new(panel_rect.right(), panel_rect.bottom() - 0.5),
                    ],
                    Stroke::new(1.0_f32, p.outline_variant),
                );
                let avail_w = ui.available_width().max(320.0);
                let container_w = avail_w.min(1280.0);
                let side_pad = ((avail_w - container_w) * 0.5 + 24.0).max(16.0);
                let inner_w = (avail_w - side_pad * 2.0).max(280.0);

                ui.horizontal_centered(|ui| {
                    ui.add_space(side_pad);
                    ui.allocate_ui_with_layout(
                        Vec2::new(inner_w, 64.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if self.show_output_folder {
                                if nav_back_button(ui, true, self.dark_mode, &p) {
                                    self.show_output_folder = false;
                                    self.confirm_clear_all = false;
                                }
                                vertical_divider(ui, 22.0, p.outline_variant);
                                draw_small_folder_icon(ui, 18.0, p.primary);
                                ui.label(rt_bold("Folder Output VitoPDF", 18.0, p.on_surface));

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        if theme_toggle_button(ui, self.dark_mode, &p, false) {
                                            self.dark_mode = !self.dark_mode;
                                            self.apply_theme(ctx);
                                        }
                                        if inner_w >= 620.0 {
                                            draw_badge_box(
                                                ui,
                                                "vitopdf_output/",
                                                p.surface_container,
                                                p.on_surface_variant,
                                                Some(p.outline_variant),
                                                8,
                                                30.0,
                                                12.0,
                                                false,
                                            );
                                        }
                                    },
                                );
                            } else if let Some(tool) = self.active_tool {
                                if nav_back_button(ui, !is_running, self.dark_mode, &p) {
                                    self.go_home();
                                    return;
                                }
                                vertical_divider(ui, 22.0, p.outline_variant);
                                draw_badge_box(
                                    ui,
                                    tool.badge(),
                                    tool.accent_color(),
                                    Color32::WHITE,
                                    None,
                                    6,
                                    24.0,
                                    11.0,
                                    true,
                                );
                                ui.label(rt_bold(tool.title(), 18.0, p.on_surface));

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        if theme_toggle_button(ui, self.dark_mode, &p, false) {
                                            self.dark_mode = !self.dark_mode;
                                            self.apply_theme(ctx);
                                        }
                                        if folder_output_nav_button(
                                            ui,
                                            self.output_files.len(),
                                            false,
                                            self.dark_mode,
                                            &p,
                                        ) && !is_running
                                        {
                                            self.open_output_folder_view();
                                        }
                                        if inner_w >= 860.0 {
                                            draw_pill_badge(
                                                ui,
                                                PillIcon::Shield,
                                                "File Asli Aman • Tidak Diubah",
                                                p.secondary_container,
                                                p.on_secondary_container,
                                                p.secondary,
                                                Color32::from_rgba_unmultiplied(38, 150, 86, 55),
                                            );
                                        }
                                    },
                                );
                            } else {
                                draw_badge_box(
                                    ui,
                                    "PDF",
                                    p.primary_btn,
                                    Color32::WHITE,
                                    None,
                                    6,
                                    28.0,
                                    12.5,
                                    true,
                                );
                                let brand_resp = ui.add(
                                    egui::Button::new(rt_bold("VitoPDF", 19.5, p.on_surface))
                                        .frame(false),
                                );
                                if brand_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if brand_resp.clicked() {
                                    self.go_home();
                                }

                                if inner_w >= 820.0 {
                                    vertical_divider(ui, 22.0, p.outline_variant);
                                    draw_pill_badge(
                                        ui,
                                        PillIcon::Shield,
                                        "100% Offline & Aman",
                                        p.secondary_container,
                                        p.on_secondary_container,
                                        p.secondary,
                                        Color32::from_rgba_unmultiplied(38, 150, 86, 55),
                                    );
                                    draw_pill_badge(
                                        ui,
                                        PillIcon::Limit,
                                        "Maks. 5 MB / file",
                                        p.surface_container,
                                        p.on_surface_variant,
                                        p.on_surface_variant,
                                        p.outline_variant,
                                    );
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        if theme_toggle_button(
                                            ui,
                                            self.dark_mode,
                                            &p,
                                            inner_w >= 620.0,
                                        ) {
                                            self.dark_mode = !self.dark_mode;
                                            self.apply_theme(ctx);
                                        }
                                        if folder_output_nav_button(
                                            ui,
                                            self.output_files.len(),
                                            self.show_output_folder,
                                            self.dark_mode,
                                            &p,
                                        ) {
                                            self.open_output_folder_view();
                                        }
                                    },
                                );
                            }
                        },
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.surface))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(24.0);
                        if self.show_output_folder {
                            self.render_output_folder_view(ui);
                        } else if let Some(tool) = self.active_tool {
                            self.render_tool_workspace(ui, ctx, tool);
                        } else {
                            self.render_home_grid(ui);
                        }
                        ui.add_space(32.0);
                    });
            });

        let is_hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if is_hovering_files && self.active_tool.is_some() && !self.show_output_folder {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(201, 36, 32, 36));
            let badge_rect = Rect::from_center_size(screen.center(), Vec2::new(420.0, 68.0));
            painter.rect(
                badge_rect,
                CornerRadius::same(12),
                p.surface_container_lowest,
                Stroke::new(2.0_f32, BRAND_RED),
                egui::StrokeKind::Inside,
            );
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Lepaskan file di sini untuk pratinjau & proses",
                font_bold(17.0),
                p.primary,
            );
        }
    }
}

impl VitoPdfApp {
    fn render_home_grid(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let avail_w = ui.available_width().max(320.0);
        let container_w = avail_w.min(1280.0);
        let side_pad = ((avail_w - container_w) * 0.5 + 24.0).max(16.0);
        let inner_w = (avail_w - side_pad * 2.0).max(280.0);
        let compact = inner_w < 680.0;
        let hero_pad: i8 = if compact { 16 } else { 24 };
        let hero_title_size = if compact { 22.0 } else { 28.0 };

        ui.horizontal(|ui| {
            ui.add_space(side_pad);
            ui.vertical(|ui| {
                ui.set_width(inner_w);

                egui::Frame::new()
                    .fill(p.surface_container_lowest)
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(hero_pad))
                    .show(ui, |ui| {
                        ui.set_width((inner_w - (hero_pad as f32 * 2.0)).max(200.0));

                        ui.horizontal_top(|ui| {
                            let chip_reserve = if compact { 0.0 } else { 96.0 };
                            let text_w = (ui.available_width() - chip_reserve).max(180.0);
                            ui.vertical(|ui| {
                                ui.set_width(text_w);
                                ui.label(rt_bold(
                                    "Studio PDF Offline: Cepat, Rapi & Aman",
                                    hero_title_size,
                                    p.on_surface,
                                ));
                                ui.add_space(8.0);
                                ui.label(rt_body(
                                    "Lihat pratinjau langsung setiap halaman sebelum menyimpan hasil. Seluruh pemrosesan berjalan 100% lokal di perangkat Anda sehingga file asli tidak pernah diubah atau diunggah ke server mana pun.",
                                    13.5,
                                    p.on_surface_variant,
                                ));
                            });

                            if !compact {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                    draw_badge_box(
                                        ui,
                                        concat!("v", env!("CARGO_PKG_VERSION")),
                                        p.subtle_bg(self.dark_mode),
                                        p.on_surface_variant,
                                        Some(p.outline_variant),
                                        8,
                                        30.0,
                                        12.0,
                                        true,
                                    );
                                });
                            }
                        });

                        ui.add_space(16.0);
                        let (div_rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(div_rect, 0.0, p.outline_variant);
                        ui.add_space(14.0);

                        let pill_cols = if inner_w >= 860.0 {
                            4
                        } else if inner_w >= 500.0 {
                            2
                        } else {
                            1
                        };
                        let pill_gap = 12.0;
                        let pill_w = (ui.available_width()
                            - pill_gap * (pill_cols as f32 - 1.0))
                            / pill_cols as f32;
                        let features: [(FeatureIcon, &str, Color32); 4] = [
                            (FeatureIcon::Lock, "File Asli Tidak Diubah", p.secondary),
                            (FeatureIcon::Eye, "Pratinjau Sebelum Simpan", ACCENT_BLUE),
                            (FeatureIcon::Offline, "Instan Tanpa Internet", p.primary),
                            (FeatureIcon::Folder, "Output Terkelola Rapi", ACCENT_PURPLE),
                        ];

                        egui::Grid::new("hero_feature_pills")
                            .spacing(Vec2::splat(pill_gap))
                            .show(ui, |ui| {
                                for (i, (icon, label, accent)) in features.iter().enumerate() {
                                    let (rect, _) = ui.allocate_exact_size(
                                        Vec2::new(pill_w.max(120.0), 38.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect(
                                        rect,
                                        CornerRadius::same(8),
                                        p.subtle_bg(self.dark_mode),
                                        Stroke::new(1.0_f32, p.outline_variant),
                                        egui::StrokeKind::Inside,
                                    );
                                    let icon_rect = Rect::from_center_size(
                                        Pos2::new(rect.left() + 20.0, rect.center().y),
                                        Vec2::splat(16.0),
                                    );
                                    draw_feature_icon(ui.painter(), icon_rect, *icon, *accent);
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 34.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        *label,
                                        font_semibold(12.2),
                                        p.on_surface,
                                    );
                                    if (i + 1) % pill_cols == 0 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });

                ui.add_space(24.0);

                ui.horizontal(|ui| {
                    ui.label(rt_bold("Pilih Alat PDF", 19.0, p.on_surface));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(rt_body(
                            "12 alat siap pakai secara offline",
                            12.5,
                            p.on_surface_variant,
                        ));
                    });
                });

                ui.add_space(14.0);

                let cols = if inner_w >= 980.0 {
                    4
                } else if inner_w >= 700.0 {
                    3
                } else if inner_w >= 460.0 {
                    2
                } else {
                    1
                };
                let spacing = 16.0;
                let card_w = (inner_w - spacing * (cols as f32 - 1.0)) / cols as f32;
                let card_h = if cols >= 3 { 158.0 } else { 142.0 };

                let mut clicked_tool: Option<Tool> = None;

                egui::Grid::new("tools_grid")
                    .spacing(Vec2::splat(spacing))
                    .show(ui, |ui| {
                        for (idx, &tool) in Tool::ALL.iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(card_w, card_h),
                                egui::Sense::click(),
                            );

                            let hovered = resp.hovered();
                            let accent = tool.accent_color();
                            let disp_accent = tool.display_accent(self.dark_mode);
                            let hover_border = Color32::from_rgba_unmultiplied(
                                disp_accent.r(),
                                disp_accent.g(),
                                disp_accent.b(),
                                185,
                            );
                            let stroke = if hovered {
                                Stroke::new(1.5_f32, hover_border)
                            } else {
                                Stroke::new(1.0_f32, p.outline_variant)
                            };
                            let bg = if hovered {
                                if self.dark_mode {
                                    p.surface_container
                                } else {
                                    Color32::from_rgb(253, 254, 255)
                                }
                            } else {
                                p.surface_container_lowest
                            };

                            ui.painter().rect(
                                rect,
                                CornerRadius::same(12),
                                bg,
                                stroke,
                                egui::StrokeKind::Inside,
                            );

                            let content_rect = rect.shrink2(Vec2::new(20.0, 18.0));
                            let mut child_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(content_rect)
                                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
                            );

                            child_ui.horizontal(|ui| {
                                let (icon_rect, _) = ui.allocate_exact_size(
                                    Vec2::splat(40.0),
                                    egui::Sense::hover(),
                                );
                                let tint_alpha = if self.dark_mode { 42 } else { 26 };
                                let icon_bg = Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    tint_alpha,
                                );
                                ui.painter().rect_filled(
                                    icon_rect,
                                    CornerRadius::same(8),
                                    icon_bg,
                                );
                                draw_tool_icon(ui.painter(), icon_rect, tool, disp_accent);

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        draw_badge_box(
                                            ui,
                                            tool.badge(),
                                            p.surface_container,
                                            p.on_surface_variant,
                                            Some(p.outline_variant),
                                            6,
                                            22.0,
                                            10.5,
                                            true,
                                        );
                                    },
                                );
                            });

                            child_ui.add_space(12.0);
                            let title_color = if hovered { disp_accent } else { p.on_surface };
                            child_ui.label(rt_bold(tool.title(), 15.5, title_color));
                            child_ui.add_space(4.0);
                            child_ui.label(rt_body(tool.description(), 12.2, p.on_surface_variant));

                            if resp.clicked() {
                                clicked_tool = Some(tool);
                            }
                            if hovered {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }

                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });

                if let Some(tool) = clicked_tool {
                    self.select_tool(tool);
                }
            });
        });
    }

    fn render_tool_workspace(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        let p = self.palette();
        let avail_w = ui.available_width().max(360.0);
        let container_w = avail_w.min(1280.0);
        let side_pad = ((avail_w - container_w) * 0.5 + 24.0).max(16.0);
        let content_w = (avail_w - side_pad * 2.0).max(320.0);
        let is_running = matches!(self.status, JobStatus::Running(_));

        ui.horizontal(|ui| {
            ui.add_space(side_pad);
            ui.vertical(|ui| {
                ui.set_width(content_w);

                // Subtle tool description line
                ui.label(
                    RichText::new(tool.description())
                        .size(13.0)
                        .color(p.on_surface_variant),
                );
                ui.add_space(16.0);

                // Responsive 2-column layout (~43% Left Controls / ~57% Right Live Preview, 24px gap)
                let use_two_cols = content_w >= 860.0;
                if use_two_cols {
                    let gap = 24.0;
                    let left_w = ((content_w - gap) * 0.42).clamp(360.0, 510.0);
                    let right_w = (content_w - left_w - gap).max(380.0);

                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(left_w);
                            self.render_left_controls(ui, ctx, tool, is_running, left_w);
                        });
                        ui.add_space(gap);
                        ui.vertical(|ui| {
                            ui.set_width(right_w);
                            self.render_live_preview_panel(ui, tool, is_running);
                        });
                    });
                } else {
                    self.render_left_controls(ui, ctx, tool, is_running, content_w);
                    ui.add_space(16.0);
                    self.render_live_preview_panel(ui, tool, is_running);
                }
            });
        });
    }

    fn render_left_controls(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        tool: Tool,
        is_running: bool,
        col_w: f32,
    ) {
        let dark = self.dark_mode;
        let p = self.palette();

        // 1. Drag & Drop Upload + File List Card
        card_frame(dark, ui, |ui| {
            ui.set_width((col_w - 40.0).max(200.0));

            // Dashed Dropzone (matching Stitch workspace_alat_gabung_pdf)
            let dz_bg = p.subtle_bg(dark);
            let dz_resp = egui::Frame::new()
                .fill(dz_bg)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(16, 16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        let pick_label = if tool.accepts_images() {
                            "+ Pilih File Gambar"
                        } else {
                            "+ Pilih File PDF"
                        };
                        let btn = egui::Button::new(rt_semibold(pick_label, 13.5, p.primary))
                            .fill(p.surface_container_lowest)
                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(160.0, 36.0));

                        if ui.add_enabled(!is_running, btn).clicked() {
                            self.pick_files(ctx);
                        }
                        ui.add_space(6.0);
                        ui.label(rt_body(
                            format!(
                                "Maks. {} / file • Drag & drop didukung",
                                pdf_ops::format_bytes(MAX_FILE_SIZE_BYTES)
                            ),
                            12.0,
                            p.on_surface_variant,
                        ));
                    });
                })
                .response;

            // Draw crisp dashed border around dropzone
            draw_dashed_rect(
                ui.painter(),
                dz_resp.rect,
                8.0,
                if dz_resp.hovered() {
                    Color32::from_rgba_unmultiplied(p.primary.r(), p.primary.g(), p.primary.b(), 160)
                } else {
                    p.outline_variant
                },
                1.5,
                6.0,
                4.0,
            );

            ui.add_space(14.0);

            // Uploaded Files List Header
            let total_bytes: u64 = self.files.iter().map(|f| f.size_bytes).sum();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Daftar File ({})", self.files.len()))
                        .size(12.0)
                        .strong()
                        .color(p.on_surface_variant),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.files.is_empty() {
                        if ui
                            .add_enabled(
                                !is_running,
                                egui::Button::new(
                                    RichText::new("Bersihkan")
                                        .size(11.5)
                                        .color(p.primary),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.files.clear();
                            self.info_loaded = None;
                            self.status = JobStatus::Idle;
                        }
                        ui.label(
                            RichText::new("•")
                                .size(11.5)
                                .color(p.outline),
                        );
                    }
                    ui.label(
                        RichText::new(pdf_ops::format_bytes(total_bytes))
                            .monospace()
                            .size(12.0)
                            .color(p.on_surface_variant),
                    );
                });
            });

            ui.add_space(8.0);

            if self.files.is_empty() {
                egui::Frame::new()
                    .fill(p.subtle_bg(dark))
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(12, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Belum ada file dipilih.")
                                    .size(12.5)
                                    .color(p.on_surface_variant),
                            );
                        });
                    });
            } else {
                let mut move_up: Option<usize> = None;
                let mut move_down: Option<usize> = None;
                let mut remove_idx: Option<usize> = None;
                let len = self.files.len();

                for (idx, entry) in self.files.iter().enumerate() {
                    let dot_color = if tool.is_multi_file() {
                        SOURCE_PALETTE[idx % SOURCE_PALETTE.len()]
                    } else {
                        tool.accent_color()
                    };

                    egui::Frame::new()
                        .fill(p.subtle_bg(dark))
                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (dot_rect, _) = ui.allocate_exact_size(
                                    Vec2::splat(10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(dot_rect.center(), 4.5, dot_color);
                                ui.add_space(4.0);

                                let actions_w = if tool.is_multi_file() { 94.0 } else { 34.0 };
                                let info_w = (ui.available_width() - actions_w).max(100.0);
                                ui.vertical(|ui| {
                                    ui.set_width(info_w);
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        RichText::new(truncate_str(&entry.file_name(), 34))
                                            .size(12.5)
                                            .strong()
                                            .color(p.on_surface),
                                    );
                                    let meta_str = match entry.page_count {
                                        Some(pc) => format!(
                                            "{} • {} hal",
                                            pdf_ops::format_bytes(entry.size_bytes),
                                            pc
                                        ),
                                        None => pdf_ops::format_bytes(entry.size_bytes),
                                    };
                                    ui.label(
                                        RichText::new(meta_str)
                                            .monospace()
                                            .size(11.5)
                                            .color(p.on_surface_variant),
                                    );
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let rm_btn = egui::Button::new(
                                            RichText::new("×").size(13.0).color(p.on_surface_variant),
                                        )
                                        .fill(p.surface_container_lowest)
                                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::splat(26.0));
                                        if ui.add_enabled(!is_running, rm_btn).clicked() {
                                            remove_idx = Some(idx);
                                        }
                                        if tool.is_multi_file() {
                                            let dn_btn = egui::Button::new(
                                                RichText::new("↓")
                                                    .size(12.0)
                                                    .color(p.on_surface_variant),
                                            )
                                            .fill(p.surface_container_lowest)
                                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                            .corner_radius(CornerRadius::same(6))
                                            .min_size(Vec2::splat(26.0));
                                            if ui
                                                .add_enabled(!is_running && idx + 1 < len, dn_btn)
                                                .clicked()
                                            {
                                                move_down = Some(idx);
                                            }
                                            let up_btn = egui::Button::new(
                                                RichText::new("↑")
                                                    .size(12.0)
                                                    .color(p.on_surface_variant),
                                            )
                                            .fill(p.surface_container_lowest)
                                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                            .corner_radius(CornerRadius::same(6))
                                            .min_size(Vec2::splat(26.0));
                                            if ui
                                                .add_enabled(!is_running && idx > 0, up_btn)
                                                .clicked()
                                            {
                                                move_up = Some(idx);
                                            }
                                        }
                                    },
                                );
                            });
                        });
                    if idx + 1 < len {
                        ui.add_space(6.0);
                    }
                }

                if let Some(i) = move_up {
                    self.files.swap(i, i - 1);
                } else if let Some(i) = move_down {
                    self.files.swap(i, i + 1);
                } else if let Some(i) = remove_idx {
                    self.files.remove(i);
                    if self.files.is_empty() {
                        self.info_loaded = None;
                    }
                }
            }
        });

        ui.add_space(16.0);

        // 2. Tool Options Card
        self.render_tool_options(ui, tool, is_running);

        ui.add_space(16.0);

        // 3. Full-width Primary Red CTA Button
        let action_text = match tool {
            Tool::Merge => "Gabungkan PDF & Simpan",
            Tool::Split => "Pisahkan PDF ke Folder Output",
            Tool::RemovePages => "Hapus Halaman & Simpan",
            Tool::ExtractPages => "Ekstrak Halaman & Simpan",
            Tool::ReorderPages => "Simpan Urutan Baru",
            Tool::Rotate => "Putar Halaman & Simpan",
            Tool::Compress => "Kompres PDF & Simpan",
            Tool::PageNumbers => "Tambahkan Nomor Halaman",
            Tool::Watermark => "Tambahkan Watermark",
            Tool::ImagesToPdf => "Buat PDF dari Gambar",
            Tool::Unlock => "Buka Password & Simpan",
            Tool::InfoMetadata => "Simpan Metadata Baru",
        };

        let can_run = !is_running && !self.files.is_empty();
        if primary_cta_button(ui, action_text, col_w, can_run, &p) {
            self.execute_active_tool(ctx.clone());
        }

        if tool == Tool::ReorderPages {
            ui.add_space(8.0);
            if secondary_full_button(
                ui,
                "Balik Semua Halaman (Reverse)",
                col_w,
                can_run,
                dark,
                &p,
            ) {
                self.execute_reverse_pages(ctx.clone());
            }
        }

        ui.add_space(14.0);

        // 4. Status Banner
        self.render_status_banner(ui);
    }

    /// Live Interactive Preview Panel for EVERY tool before execution.
    fn render_live_preview_panel(&mut self, ui: &mut egui::Ui, tool: Tool, is_running: bool) {
        let dark = self.dark_mode;
        let p = self.palette();
        card_frame(dark, ui, |ui| {
            // Preview Header
            let total_pages: usize = self.files.iter().map(|f| f.pages.len()).sum();
            let total_bytes: u64 = self.files.iter().map(|f| f.size_bytes).sum();

            ui.horizontal(|ui| {
                let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
                draw_feature_icon(ui.painter(), icon_r, FeatureIcon::Eye, ACCENT_BLUE);
                ui.label(rt_bold(
                    "Pratinjau Langsung (Sebelum Disimpan)",
                    17.0,
                    p.on_surface,
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.files.is_empty() {
                        let summary = if tool.accepts_images() {
                            format!("{} gambar", self.files.len())
                        } else {
                            format!("{} file • {} halaman total", self.files.len(), total_pages)
                        };
                        ui.label(
                            RichText::new(summary)
                                .monospace()
                                .size(12.0)
                                .color(p.on_surface_variant),
                        );
                    }
                });
            });

            if !self.files.is_empty() {
                ui.add_space(10.0);
                render_size_limit_bar(ui, total_bytes, &p);
            }

            ui.add_space(12.0);
            let (div_r, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 1.0),
                egui::Sense::hover(),
            );
            ui.painter().rect_filled(div_r, 0.0, p.outline_variant);
            ui.add_space(14.0);

            if self.files.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Pilih atau seret file di sebelah kiri")
                            .size(15.0)
                            .strong()
                            .color(p.on_surface_variant),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Pratinjau halaman, urutan, pemisahan, rotasi, atau watermark akan muncul langsung di sini sebelum disimpan.",
                        )
                        .size(12.5)
                        .color(p.on_surface_variant),
                    );
                });
                ui.add_space(44.0);
                return;
            }

            match tool {
                Tool::Merge => self.preview_merge(ui),
                Tool::Split => self.preview_split(ui),
                Tool::RemovePages => self.preview_remove_pages(ui, is_running),
                Tool::ExtractPages => self.preview_extract_pages(ui, is_running),
                Tool::ReorderPages => self.preview_reorder_pages(ui),
                Tool::Rotate => self.preview_rotate(ui),
                Tool::Compress => self.preview_compress(ui),
                Tool::PageNumbers => self.preview_page_numbers(ui),
                Tool::Watermark => self.preview_watermark(ui),
                Tool::ImagesToPdf => self.preview_images_to_pdf(ui),
                Tool::Unlock => self.preview_unlock(ui),
                Tool::InfoMetadata => self.preview_metadata(ui),
            }
        });
    }

    fn preview_merge(&self, ui: &mut egui::Ui) {
        let total_pages: usize = self.files.iter().map(|f| f.pages.len()).sum();
        let est_bytes: u64 = self.files.iter().map(|f| f.size_bytes).sum();

        ui.label(
            RichText::new(format!(
                "Urutan hasil gabungan: {} file • {} halaman • Estimasi ukuran {}",
                self.files.len(),
                total_pages,
                pdf_ops::format_bytes(est_bytes)
            ))
            .size(12.5)
            .strong(),
        );
        ui.add_space(10.0);

        if total_pages == 0 {
            ui.label(RichText::new("Tidak ada halaman yang terbaca.").weak());
            return;
        }

        let mut output_idx = 0usize;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for (file_idx, entry) in self.files.iter().enumerate() {
                let accent = SOURCE_PALETTE[file_idx % SOURCE_PALETTE.len()];
                let short_name = truncate_str(&entry.file_name(), 16);
                for page in &entry.pages {
                    output_idx += 1;
                    if output_idx > 36 {
                        break;
                    }
                    draw_page_thumb_card(
                        ui,
                        self.dark_mode,
                        page,
                        0,
                        &format!("#{output_idx}"),
                        &format!("F{} • Hal {}", file_idx + 1, page.page_num),
                        Some(&short_name),
                        accent,
                        false,
                        false,
                    );
                }
            }
        });
        if total_pages > 36 {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("... dan {} halaman lainnya.", total_pages - 36))
                    .size(12.0)
                    .weak(),
            );
        }
    }

    fn preview_split(&self, ui: &mut egui::Ui) {
        let entry = &self.files[0];
        let total = entry.pages.len() as u32;
        if total == 0 {
            ui.label(RichText::new("PDF tidak memiliki halaman.").weak());
            return;
        }

        let groups_res: Result<Vec<Vec<u32>>, String> = match self.split_choice {
            SplitModeChoice::ByRanges => pdf_ops::parse_split_ranges(&self.split_ranges, total),
            SplitModeChoice::EveryN => {
                if self.split_every_n == 0 {
                    Err("Jumlah halaman per file minimal 1.".to_string())
                } else {
                    let mut g = Vec::new();
                    let mut s = 1;
                    while s <= total {
                        let e = (s + self.split_every_n - 1).min(total);
                        g.push((s..=e).collect());
                        s = e + 1;
                    }
                    Ok(g)
                }
            }
            SplitModeChoice::EveryPage => Ok((1..=total).map(|p| vec![p]).collect()),
        };

        match groups_res {
            Err(e) => {
                ui.label(RichText::new(format!("Rentang belum valid: {e}")).color(BRAND_RED));
            }
            Ok(groups) => {
                ui.label(
                    RichText::new(format!(
                        "Akan menghasilkan {} file PDF terpisah dari {total} halaman:",
                        groups.len()
                    ))
                    .size(12.5)
                    .strong(),
                );
                ui.add_space(8.0);

                for (g_idx, group) in groups.iter().take(12).enumerate() {
                    let accent = SOURCE_PALETTE[g_idx % SOURCE_PALETTE.len()];
                    let bg = if self.dark_mode {
                        Color32::from_rgb(38, 42, 52)
                    } else {
                        Color32::from_rgb(248, 250, 253)
                    };
                    egui::Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(1.0_f32, accent))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                pill_badge(
                                    ui,
                                    &format!("File Output {}", g_idx + 1),
                                    accent,
                                    Color32::WHITE,
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} halaman ({})",
                                        group.len(),
                                        pdf_ops::format_page_spec(group)
                                    ))
                                    .size(12.0)
                                    .weak(),
                                );
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                for &pnum in group.iter().take(8) {
                                    if let Some(page) = entry.pages.get((pnum - 1) as usize) {
                                        draw_page_thumb_card(
                                            ui,
                                            self.dark_mode,
                                            page,
                                            0,
                                            &format!("Hal {pnum}"),
                                            "Masuk",
                                            None,
                                            accent,
                                            false,
                                            false,
                                        );
                                    }
                                }
                                if group.len() > 8 {
                                    ui.label(
                                        RichText::new(format!("+{} hal", group.len() - 8)).weak(),
                                    );
                                }
                            });
                        });
                    ui.add_space(8.0);
                }
                if groups.len() > 12 {
                    ui.label(
                        RichText::new(format!("... dan {} file pecahan lainnya.", groups.len() - 12))
                            .size(12.0)
                            .weak(),
                    );
                }
            }
        }
    }

    fn preview_remove_pages(&mut self, ui: &mut egui::Ui, is_running: bool) {
        let total = self.files[0].pages.len() as u32;
        if total == 0 {
            return;
        }
        let mut to_remove: HashSet<u32> = pdf_ops::parse_page_spec(&self.remove_spec, total)
            .unwrap_or_default()
            .into_iter()
            .collect();

        let kept_count = (total as usize).saturating_sub(to_remove.len());
        ui.label(
            RichText::new(format!(
                "Klik kartu halaman untuk memilih/membatalkan hapus • Dihapus: {} • Disimpan: {}",
                to_remove.len(),
                kept_count
            ))
            .size(12.5)
            .strong(),
        );
        if kept_count == 0 {
            ui.label(
                RichText::new("Peringatan: Minimal harus menyisakan 1 halaman.")
                    .size(12.0)
                    .color(BRAND_RED),
            );
        }
        ui.add_space(8.0);

        let pages_clone = self.files[0].pages.clone();
        let mut toggled: Option<u32> = None;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for page in pages_clone.iter().take(40) {
                let marked = to_remove.contains(&page.page_num);
                let clicked = draw_page_thumb_card(
                    ui,
                    self.dark_mode,
                    page,
                    0,
                    &format!("Hal {}", page.page_num),
                    if marked { "HAPUS" } else { "SIMPAN" },
                    None,
                    if marked { BRAND_RED } else { SAFE_GREEN },
                    marked,
                    !is_running,
                );
                if clicked {
                    toggled = Some(page.page_num);
                }
            }
        });

        if let Some(p) = toggled {
            if !to_remove.remove(&p) {
                to_remove.insert(p);
            }
            let list: Vec<u32> = to_remove.into_iter().collect();
            self.remove_spec = pdf_ops::format_page_spec(&list);
        }
    }

    fn preview_extract_pages(&mut self, ui: &mut egui::Ui, is_running: bool) {
        let total = self.files[0].pages.len() as u32;
        if total == 0 {
            return;
        }
        let mut selected: HashSet<u32> = pdf_ops::parse_page_spec(&self.extract_spec, total)
            .unwrap_or_default()
            .into_iter()
            .collect();

        ui.label(
            RichText::new(format!(
                "Klik kartu halaman untuk memilih halaman yang diekstrak • Terpilih: {} dari {total} halaman",
                selected.len()
            ))
            .size(12.5)
            .strong(),
        );
        ui.add_space(8.0);

        let pages_clone = self.files[0].pages.clone();
        let mut toggled: Option<u32> = None;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for page in pages_clone.iter().take(40) {
                let is_sel = selected.contains(&page.page_num);
                let clicked = draw_page_thumb_card(
                    ui,
                    self.dark_mode,
                    page,
                    0,
                    &format!("Hal {}", page.page_num),
                    if is_sel { "EKSTRAK" } else { "Lewati" },
                    None,
                    if is_sel {
                        Tool::ExtractPages.accent_color()
                    } else {
                        Color32::GRAY
                    },
                    !is_sel,
                    !is_running,
                );
                if clicked {
                    toggled = Some(page.page_num);
                }
            }
        });

        if let Some(p) = toggled {
            if !selected.remove(&p) {
                selected.insert(p);
            }
            let list: Vec<u32> = selected.into_iter().collect();
            self.extract_spec = pdf_ops::format_page_spec(&list);
        }
    }

    fn preview_reorder_pages(&mut self, ui: &mut egui::Ui) {
        let total = self.files[0].pages.len() as u32;
        if total == 0 {
            return;
        }

        ui.horizontal(|ui| {
            if ui.button("Reset 1-N").clicked() {
                self.reorder_spec = format!("1-{total}");
            }
            if ui.button("Urutan Terbalik (N-1)").clicked() {
                self.reorder_spec = format!("{total}-1");
            }
        });
        ui.add_space(6.0);

        match pdf_ops::parse_page_spec(&self.reorder_spec, total) {
            Err(e) => {
                ui.label(RichText::new(format!("Urutan belum valid: {e}")).color(BRAND_RED));
            }
            Ok(order) => {
                ui.label(
                    RichText::new(format!(
                        "Pratinjau urutan akhir ({} halaman):",
                        order.len()
                    ))
                    .size(12.5)
                    .strong(),
                );
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                    for (pos, &orig_p) in order.iter().take(36).enumerate() {
                        if let Some(page) = self.files[0].pages.get((orig_p - 1) as usize) {
                            draw_page_thumb_card(
                                ui,
                                self.dark_mode,
                                page,
                                0,
                                &format!("Hasil #{}", pos + 1),
                                &format!("Asli Hal {orig_p}"),
                                None,
                                Tool::ReorderPages.accent_color(),
                                false,
                                false,
                            );
                        }
                    }
                });
            }
        }
    }

    fn preview_rotate(&self, ui: &mut egui::Ui) {
        let entry = &self.files[0];
        let total = entry.pages.len() as u32;
        if total == 0 {
            return;
        }

        let target_set: HashSet<u32> = if self.rotate_pages.trim().is_empty() {
            (1..=total).collect()
        } else {
            match pdf_ops::parse_page_spec(&self.rotate_pages, total) {
                Ok(v) => v.into_iter().collect(),
                Err(e) => {
                    ui.label(RichText::new(format!("Halaman belum valid: {e}")).color(BRAND_RED));
                    return;
                }
            }
        };

        ui.label(
            RichText::new(format!(
                "{} dari {total} halaman akan diputar {}° searah jarum jam:",
                target_set.len(),
                self.rotate_angle
            ))
            .size(12.5)
            .strong(),
        );
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for page in entry.pages.iter().take(36) {
                let will_rot = target_set.contains(&page.page_num);
                let delta = if will_rot { self.rotate_angle } else { 0 };
                let badge = if will_rot {
                    format!("↻ {}°", self.rotate_angle)
                } else {
                    "Tetap".to_string()
                };
                draw_page_thumb_card(
                    ui,
                    self.dark_mode,
                    page,
                    delta,
                    &format!("Hal {}", page.page_num),
                    &badge,
                    None,
                    if will_rot {
                        Tool::Rotate.accent_color()
                    } else {
                        Color32::GRAY
                    },
                    false,
                    false,
                );
            }
        });
    }

    fn preview_compress(&self, ui: &mut egui::Ui) {
        let entry = &self.files[0];
        ui.label(
            RichText::new(format!(
                "Dokumen siap dikompresi: {} halaman • Ukuran saat ini {}",
                entry.pages.len(),
                pdf_ops::format_bytes(entry.size_bytes)
            ))
            .size(12.5)
            .strong(),
        );
        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for page in entry.pages.iter().take(16) {
                draw_page_thumb_card(
                    ui,
                    self.dark_mode,
                    page,
                    0,
                    &format!("Hal {}", page.page_num),
                    "Lossless",
                    None,
                    Tool::Compress.accent_color(),
                    false,
                    false,
                );
            }
        });
    }

    fn preview_page_numbers(&self, ui: &mut egui::Ui) {
        let entry = &self.files[0];
        let total = entry.pages.len().max(1) as u32;
        ui.label(
            RichText::new("Simulasi posisi & format nomor halaman (Halaman 1 & 2):")
                .size(12.5)
                .strong(),
        );
        ui.add_space(10.0);

        let show_count = total.min(2);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(16.0, 12.0);
            for idx in 0..show_count {
                let page_w = 190.0;
                let page_h = 255.0;
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(page_w, page_h), egui::Sense::hover());
                let painter = ui.painter();

                painter.rect(
                    rect,
                    CornerRadius::same(6),
                    Color32::WHITE,
                    Stroke::new(1.2_f32, Color32::from_rgb(200, 206, 218)),
                    egui::StrokeKind::Inside,
                );

                // Fake document content lines
                for line in 0..7 {
                    let ly = rect.top() + 44.0 + line as f32 * 22.0;
                    let lw = if line == 0 {
                        page_w * 0.55
                    } else if line == 6 {
                        page_w * 0.45
                    } else {
                        page_w * 0.78
                    };
                    let lrect =
                        Rect::from_min_size(Pos2::new(rect.left() + 20.0, ly), Vec2::new(lw, 6.0));
                    painter.rect_filled(lrect, 3.0, Color32::from_rgb(232, 236, 244));
                }

                // Page label at center faint
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("Halaman {}", idx + 1),
                    FontId::proportional(13.0),
                    Color32::from_rgb(160, 168, 180),
                );

                // Render live page number stamp
                if !(self.page_num_opts.skip_first_page && idx == 0) {
                    let num = self.page_num_opts.start_number + idx;
                    let total_disp = self.page_num_opts.start_number + total - 1;
                    let text = self.page_num_opts.format.format(num, total_disp);

                    let m_px = (self.page_num_opts.margin * 0.35).clamp(6.0, 26.0);
                    let (pos, align) = match self.page_num_opts.position {
                        Position::TopLeft => {
                            (Pos2::new(rect.left() + m_px, rect.top() + m_px), egui::Align2::LEFT_TOP)
                        }
                        Position::TopCenter => {
                            (Pos2::new(rect.center().x, rect.top() + m_px), egui::Align2::CENTER_TOP)
                        }
                        Position::TopRight => {
                            (Pos2::new(rect.right() - m_px, rect.top() + m_px), egui::Align2::RIGHT_TOP)
                        }
                        Position::BottomLeft => (
                            Pos2::new(rect.left() + m_px, rect.bottom() - m_px),
                            egui::Align2::LEFT_BOTTOM,
                        ),
                        Position::BottomCenter => (
                            Pos2::new(rect.center().x, rect.bottom() - m_px),
                            egui::Align2::CENTER_BOTTOM,
                        ),
                        Position::BottomRight => (
                            Pos2::new(rect.right() - m_px, rect.bottom() - m_px),
                            egui::Align2::RIGHT_BOTTOM,
                        ),
                    };

                    let scaled_font = (self.page_num_opts.font_size * 0.85).clamp(8.5, 22.0);
                    painter.text(
                        pos,
                        align,
                        text,
                        FontId::proportional(scaled_font),
                        Tool::PageNumbers.accent_color(),
                    );
                } else {
                    painter.text(
                        Pos2::new(rect.center().x, rect.bottom() - 12.0),
                        egui::Align2::CENTER_BOTTOM,
                        "(Sampul dilewati)",
                        FontId::proportional(10.5),
                        Color32::GRAY,
                    );
                }
            }
        });
    }

    fn preview_watermark(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Simulasi tampilan watermark pada halaman PDF:")
                .size(12.5)
                .strong(),
        );
        ui.add_space(10.0);

        ui.vertical_centered(|ui| {
            let page_w = 230.0;
            let page_h = 310.0;
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(page_w, page_h), egui::Sense::hover());
            let painter = ui.painter();

            painter.rect(
                rect,
                CornerRadius::same(8),
                Color32::WHITE,
                Stroke::new(1.2_f32, Color32::from_rgb(200, 206, 218)),
                egui::StrokeKind::Inside,
            );

            // Sample page text lines
            for line in 0..9 {
                let ly = rect.top() + 36.0 + line as f32 * 25.0;
                let lw = if line % 3 == 0 {
                    page_w * 0.62
                } else {
                    page_w * 0.8
                };
                let lrect =
                    Rect::from_min_size(Pos2::new(rect.left() + 22.0, ly), Vec2::new(lw, 6.0));
                painter.rect_filled(lrect, 3.0, Color32::from_rgb(232, 236, 244));
            }

            // Watermark text overlay
            let text = if self.watermark_opts.text.trim().is_empty() {
                "(Teks kosong)"
            } else {
                self.watermark_opts.text.trim()
            };
            let [r, g, b] = self.watermark_opts.color;
            let alpha = (self.watermark_opts.opacity.clamp(0.05, 1.0) * 255.0) as u8;
            let wm_color = Color32::from_rgba_unmultiplied(
                (r * 255.0) as u8,
                (g * 255.0) as u8,
                (b * 255.0) as u8,
                alpha,
            );

            let wm_pos = match self.watermark_opts.placement {
                WatermarkPlacement::CenterDiagonal | WatermarkPlacement::CenterHorizontal => {
                    rect.center()
                }
                WatermarkPlacement::TopHeader => Pos2::new(rect.center().x, rect.top() + 22.0),
                WatermarkPlacement::BottomFooter => {
                    Pos2::new(rect.center().x, rect.bottom() - 22.0)
                }
            };

            let font_px = (self.watermark_opts.font_size * 0.45).clamp(11.0, 42.0);
            let galley = painter.layout_no_wrap(
                text.to_string(),
                FontId::proportional(font_px),
                wm_color,
            );
            let angle_rad = if self.watermark_opts.placement == WatermarkPlacement::CenterDiagonal {
                -self.watermark_opts.angle_deg.to_radians()
            } else {
                0.0
            };

            // Center rotated galley around wm_pos
            let half = galley.size() * 0.5;
            let cos = angle_rad.cos();
            let sin = angle_rad.sin();
            let draw_pos = Pos2::new(
                wm_pos.x - (half.x * cos - half.y * sin),
                wm_pos.y - (half.x * sin + half.y * cos),
            );

            painter.add(egui::epaint::TextShape {
                pos: draw_pos,
                galley,
                underline: Stroke::NONE,
                fallback_color: wm_color,
                override_text_color: Some(wm_color),
                opacity_factor: 1.0,
                angle: angle_rad,
            });
        });
    }

    fn preview_images_to_pdf(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(format!(
                "Pratinjau {} gambar -> {} halaman PDF ({}):",
                self.files.len(),
                self.files.len(),
                self.image_page_size.label()
            ))
            .size(12.5)
            .strong(),
        );
        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
            for (idx, entry) in self.files.iter().enumerate() {
                let (card_w, card_h) = match self.image_page_size {
                    ImagePageSize::A4Landscape => (150.0, 108.0),
                    _ => (116.0, 152.0),
                };

                ui.vertical(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(card_w, card_h), egui::Sense::hover());
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(6),
                        Color32::WHITE,
                        Stroke::new(1.2_f32, Tool::ImagesToPdf.accent_color()),
                        egui::StrokeKind::Inside,
                    );

                    if let Some((tex, iw, ih)) = &entry.image_thumb {
                        let m = if self.image_page_size == ImagePageSize::FitToImage {
                            2.0
                        } else {
                            (self.image_margin * 0.25).clamp(2.0, 16.0)
                        };
                        let inner = rect.shrink(m);
                        let scale = (inner.width() / *iw as f32).min(inner.height() / *ih as f32);
                        let dw = *iw as f32 * scale;
                        let dh = *ih as f32 * scale;
                        let img_rect = Rect::from_center_size(inner.center(), Vec2::new(dw, dh));
                        ui.painter().image(
                            tex.id(),
                            img_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.label(
                        RichText::new(format!(
                            "Hal {} • {}",
                            idx + 1,
                            truncate_str(&entry.file_name(), 14)
                        ))
                        .size(11.0)
                        .weak(),
                    );
                });
            }
        });
    }

    fn preview_unlock(&self, ui: &mut egui::Ui) {
        let entry = &self.files[0];
        let locked = entry.is_encrypted;
        let badge_color = if locked {
            BRAND_RED
        } else {
            SAFE_GREEN
        };
        pill_badge(
            ui,
            if locked {
                "Status: PDF Terkunci Password"
            } else {
                "Status: PDF Tidak Terkunci"
            },
            badge_color,
            Color32::WHITE,
        );
        ui.add_space(10.0);
        ui.label(RichText::new(format!("Nama file: {}", entry.file_name())).strong());
        ui.label(format!(
            "Ukuran: {} • Versi PDF: {}",
            pdf_ops::format_bytes(entry.size_bytes),
            entry.pdf_version.as_deref().unwrap_or("-")
        ));
        ui.add_space(8.0);
        ui.label(
            RichText::new(
                "Catatan keamanan: Proses dekripsi berjalan 100% lokal di komputer Anda. Password tidak disimpan dan file asli tetap utuh.",
            )
            .size(12.0)
            .weak(),
        );
    }

    fn preview_metadata(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Pratinjau Kartu Metadata yang Akan Disimpan:")
                .size(12.5)
                .strong(),
        );
        ui.add_space(8.0);

        let bg = if self.dark_mode {
            Color32::from_rgb(38, 42, 52)
        } else {
            Color32::from_rgb(248, 250, 254)
        };
        egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, Tool::InfoMetadata.accent_color()))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                fn show_or_dash(s: &str) -> &str {
                    if s.trim().is_empty() {
                        "-"
                    } else {
                        s.trim()
                    }
                }
                ui.label(
                    RichText::new(show_or_dash(&self.meta_edit.title))
                        .strong()
                        .size(17.0),
                );
                ui.add_space(4.0);
                ui.label(format!("Penulis: {}", show_or_dash(&self.meta_edit.author)));
                ui.label(format!("Subjek: {}", show_or_dash(&self.meta_edit.subject)));
                ui.label(format!(
                    "Kata Kunci: {}",
                    show_or_dash(&self.meta_edit.keywords)
                ));
                ui.label(format!("Pembuat: {}", show_or_dash(&self.meta_edit.creator)));
                ui.label(RichText::new("Producer: VitoPDF (Rust)").size(11.5).weak());
            });

        if !self.files[0].pages.is_empty() {
            ui.add_space(12.0);
            ui.label(RichText::new("Cuplikan Halaman Dokumen:").size(12.0).weak());
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for page in self.files[0].pages.iter().take(6) {
                    draw_page_thumb_card(
                        ui,
                        self.dark_mode,
                        page,
                        0,
                        &format!("Hal {}", page.page_num),
                        "PDF",
                        None,
                        Tool::InfoMetadata.accent_color(),
                        false,
                        false,
                    );
                }
            });
        }
    }

    fn render_tool_options(&mut self, ui: &mut egui::Ui, tool: Tool, is_running: bool) {
        let dark = self.dark_mode;
        let p = self.palette();
        match tool {
            Tool::Merge => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Opsi Penggabungan", 15.0, p.on_surface));
                    ui.add_space(4.0);
                    ui.label(rt_body(
                        "Gunakan tombol ↑ / ↓ di atas untuk mengatur urutan file. Pratinjau di sebelah kanan langsung diperbarui.",
                        12.5,
                        p.on_surface_variant,
                    ));
                });
            }
            Tool::Split => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Mode Pemisahan", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.radio_value(
                                &mut self.split_choice,
                                SplitModeChoice::ByRanges,
                                "Rentang",
                            );
                            ui.radio_value(
                                &mut self.split_choice,
                                SplitModeChoice::EveryN,
                                "Setiap N Hal",
                            );
                            ui.radio_value(
                                &mut self.split_choice,
                                SplitModeChoice::EveryPage,
                                "Tiap 1 Hal",
                            );
                        });
                        ui.add_space(8.0);
                        match self.split_choice {
                            SplitModeChoice::ByRanges => {
                                ui.horizontal(|ui| {
                                    ui.label("Rentang:");
                                    ui.text_edit_singleline(&mut self.split_ranges);
                                });
                                ui.add_space(4.0);
                                ui.label(rt_body(
                                    "Contoh: 1-2, 3-5, 6-end",
                                    11.5,
                                    p.on_surface_variant,
                                ));
                            }
                            SplitModeChoice::EveryN => {
                                ui.horizontal(|ui| {
                                    ui.label("Halaman per file:");
                                    ui.add(
                                        egui::DragValue::new(&mut self.split_every_n)
                                            .range(1..=1000),
                                    );
                                });
                            }
                            SplitModeChoice::EveryPage => {
                                ui.label(rt_body(
                                    "Tiap halaman menjadi 1 file PDF terpisah.",
                                    12.0,
                                    p.on_surface_variant,
                                ));
                            }
                        }
                    });
                });
            }
            Tool::RemovePages => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Halaman yang Akan Dihapus", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Nomor:");
                            ui.text_edit_singleline(&mut self.remove_spec);
                        });
                        ui.add_space(4.0);
                        ui.label(rt_body(
                            "Ketik (contoh: 2, 4-5) atau klik kartu halaman di pratinjau.",
                            11.5,
                            p.on_surface_variant,
                        ));
                    });
                });
            }
            Tool::ExtractPages => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Halaman yang Akan Diekstrak", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Nomor:");
                            ui.text_edit_singleline(&mut self.extract_spec);
                        });
                        ui.add_space(4.0);
                        ui.label(rt_body(
                            "Ketik (contoh: 1-3, 5) atau klik kartu halaman di pratinjau.",
                            11.5,
                            p.on_surface_variant,
                        ));
                    });
                });
            }
            Tool::ReorderPages => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Urutan Halaman Baru", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Urutan:");
                            ui.text_edit_singleline(&mut self.reorder_spec);
                        });
                        ui.add_space(4.0);
                        ui.label(rt_body(
                            "Contoh: 3, 1, 2, 4-end (duplikasi seperti 1, 1, 2 juga bisa).",
                            11.5,
                            p.on_surface_variant,
                        ));
                    });
                });
            }
            Tool::Rotate => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Pengaturan Rotasi", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Sudut:");
                            ui.radio_value(&mut self.rotate_angle, 90, "90°");
                            ui.radio_value(&mut self.rotate_angle, 180, "180°");
                            ui.radio_value(&mut self.rotate_angle, 270, "270° (90° Kiri)");
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label("Halaman (kosong = semua):");
                            ui.text_edit_singleline(&mut self.rotate_pages);
                        });
                    });
                });
            }
            Tool::Compress => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Kompresi PDF Lossless", 15.0, p.on_surface));
                    ui.add_space(4.0);
                    ui.label(rt_body(
                        "Mengompres stream (FlateDecode) dan membersihkan objek tak terpakai tanpa mengurangi ketajaman teks.",
                        12.5,
                        p.on_surface_variant,
                    ));
                });
            }
            Tool::PageNumbers => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Pengaturan Nomor Halaman", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        egui::Grid::new("pagenum_grid")
                            .num_columns(2)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Posisi:");
                                egui::ComboBox::from_id_salt("pn_pos")
                                    .selected_text(self.page_num_opts.position.label())
                                    .show_ui(ui, |ui| {
                                        for pos in Position::ALL {
                                            ui.selectable_value(
                                                &mut self.page_num_opts.position,
                                                pos,
                                                pos.label(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label("Format:");
                                egui::ComboBox::from_id_salt("pn_fmt")
                                    .selected_text(self.page_num_opts.format.label())
                                    .show_ui(ui, |ui| {
                                        for fmt in PageNumberFormat::ALL {
                                            ui.selectable_value(
                                                &mut self.page_num_opts.format,
                                                fmt,
                                                fmt.label(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label("Ukuran Font:");
                                ui.add(
                                    egui::Slider::new(&mut self.page_num_opts.font_size, 7.0..=36.0),
                                );
                                ui.end_row();

                                ui.label("Margin Tepi:");
                                ui.add(
                                    egui::Slider::new(&mut self.page_num_opts.margin, 8.0..=72.0),
                                );
                                ui.end_row();

                                ui.label("Nomor Awal:");
                                ui.add(
                                    egui::DragValue::new(&mut self.page_num_opts.start_number)
                                        .range(1..=9999),
                                );
                                ui.end_row();

                                ui.label("Sampul:");
                                ui.checkbox(
                                    &mut self.page_num_opts.skip_first_page,
                                    "Lewati halaman 1",
                                );
                                ui.end_row();
                            });
                    });
                });
            }
            Tool::Watermark => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Pengaturan Watermark", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        egui::Grid::new("wm_grid")
                            .num_columns(2)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Teks:");
                                ui.text_edit_singleline(&mut self.watermark_opts.text);
                                ui.end_row();

                                ui.label("Posisi:");
                                egui::ComboBox::from_id_salt("wm_place")
                                    .selected_text(self.watermark_opts.placement.label())
                                    .show_ui(ui, |ui| {
                                        for p in WatermarkPlacement::ALL {
                                            ui.selectable_value(
                                                &mut self.watermark_opts.placement,
                                                p,
                                                p.label(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label("Ukuran Font:");
                                ui.add(
                                    egui::Slider::new(
                                        &mut self.watermark_opts.font_size,
                                        12.0..=120.0,
                                    ),
                                );
                                ui.end_row();

                                ui.label("Opacity:");
                                ui.add(
                                    egui::Slider::new(&mut self.watermark_opts.opacity, 0.05..=1.0),
                                );
                                ui.end_row();

                                if self.watermark_opts.placement
                                    == WatermarkPlacement::CenterDiagonal
                                {
                                    ui.label("Sudut (°):");
                                    ui.add(
                                        egui::Slider::new(
                                            &mut self.watermark_opts.angle_deg,
                                            -90.0..=90.0,
                                        ),
                                    );
                                    ui.end_row();
                                }

                                ui.label("Warna:");
                                ui.color_edit_button_rgb(&mut self.watermark_opts.color);
                                ui.end_row();
                            });
                    });
                });
            }
            Tool::ImagesToPdf => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Pengaturan Halaman PDF", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        egui::Grid::new("img_grid")
                            .num_columns(2)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Ukuran:");
                                egui::ComboBox::from_id_salt("img_size")
                                    .selected_text(self.image_page_size.label())
                                    .show_ui(ui, |ui| {
                                        for s in ImagePageSize::ALL {
                                            ui.selectable_value(
                                                &mut self.image_page_size,
                                                s,
                                                s.label(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                if self.image_page_size != ImagePageSize::FitToImage {
                                    ui.label("Margin (pt):");
                                    ui.add(egui::Slider::new(&mut self.image_margin, 0.0..=72.0));
                                    ui.end_row();
                                }
                            });
                    });
                });
            }
            Tool::Unlock => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Buka Proteksi Password", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Password:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.unlock_password)
                                    .password(true),
                            );
                        });
                    });
                });
            }
            Tool::InfoMetadata => {
                if let Some(info) = &self.info_loaded {
                    card_frame(dark, ui, |ui| {
                        ui.label(rt_bold("Ringkasan File", 15.0, p.on_surface));
                        ui.add_space(6.0);
                        ui.label(format!(
                            "PDF {} • {} halaman • {}",
                            info.version,
                            info.page_count,
                            pdf_ops::format_bytes(info.file_size)
                        ));
                        if let Some((w, h)) = info.first_page_size_pt {
                            ui.label(rt_body(
                                format!(
                                    "Dimensi Hal. 1: {:.0} × {:.0} pt ({:.0} × {:.0} mm)",
                                    w,
                                    h,
                                    w * 0.352778,
                                    h * 0.352778
                                ),
                                12.0,
                                p.on_surface_variant,
                            ));
                        }
                    });
                    ui.add_space(10.0);
                }
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Edit Metadata", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        egui::Grid::new("meta_edit_grid")
                            .num_columns(2)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Judul:");
                                ui.text_edit_singleline(&mut self.meta_edit.title);
                                ui.end_row();
                                ui.label("Penulis:");
                                ui.text_edit_singleline(&mut self.meta_edit.author);
                                ui.end_row();
                                ui.label("Subjek:");
                                ui.text_edit_singleline(&mut self.meta_edit.subject);
                                ui.end_row();
                                ui.label("Kata Kunci:");
                                ui.text_edit_singleline(&mut self.meta_edit.keywords);
                                ui.end_row();
                                ui.label("Pembuat:");
                                ui.text_edit_singleline(&mut self.meta_edit.creator);
                                ui.end_row();
                            });
                    });
                });
            }
        }
    }

    fn render_output_folder_view(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let dark = self.dark_mode;
        let avail_w = ui.available_width().max(340.0);
        let container_w = avail_w.min(1280.0);
        let side_pad = ((avail_w - container_w) * 0.5 + 24.0).max(16.0);
        let max_w = (avail_w - side_pad * 2.0).max(300.0);

        ui.horizontal(|ui| {
            ui.add_space(side_pad);
            ui.vertical(|ui| {
                ui.set_width(max_w);

                let total_bytes: u64 = self.output_files.iter().map(|f| f.size_bytes).sum();
                let count = self.output_files.len();

                card_frame(dark, ui, |ui| {
                    ui.set_width((max_w - 40.0).max(200.0));
                    let render_metrics = |ui: &mut egui::Ui| {
                        ui.horizontal(|ui| {
                            let (m1_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                m1_rect,
                                CornerRadius::same(8),
                                p.primary_container,
                            );
                            draw_doc_icon(ui.painter(), m1_rect, p.on_primary_container);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(rt_semibold(
                                    "Total File Tersimpan",
                                    11.5,
                                    p.on_surface_variant,
                                ));
                                ui.label(rt_bold(format!("{count} File PDF"), 18.5, p.on_surface));
                            });

                            ui.add_space(12.0);
                            vertical_divider(ui, 34.0, p.outline_variant);
                            ui.add_space(12.0);

                            let (m2_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                m2_rect,
                                CornerRadius::same(8),
                                p.secondary_container,
                            );
                            draw_drive_icon(ui.painter(), m2_rect, p.on_secondary_container);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(rt_semibold(
                                    "Total Penyimpanan",
                                    11.5,
                                    p.on_surface_variant,
                                ));
                                ui.label(rt_bold(
                                    pdf_ops::format_bytes(total_bytes),
                                    18.5,
                                    p.on_surface,
                                ));
                            });
                        });
                    };

                    let mut do_refresh = false;
                    let mut do_explorer = false;
                    let mut do_confirm_open = false;
                    let mut do_confirm_cancel = false;
                    let mut do_clear_all = false;

                    let mut render_actions = |ui: &mut egui::Ui| {
                        let ref_btn = egui::Button::new(rt_semibold("Refresh", 12.2, p.on_surface))
                            .fill(p.subtle_bg(dark))
                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(0.0, 34.0));
                        if ui.add(ref_btn).clicked() {
                            do_refresh = true;
                        }

                        let exp_btn = egui::Button::new(rt_semibold(
                            "Buka di Explorer",
                            12.2,
                            p.on_surface,
                        ))
                        .fill(p.subtle_bg(dark))
                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(0.0, 34.0));
                        if ui.add(exp_btn).clicked() {
                            do_explorer = true;
                        }

                        if self.confirm_clear_all {
                            let yes_btn = egui::Button::new(rt_semibold(
                                "Ya, Hapus Semua",
                                12.2,
                                p.on_primary_btn,
                            ))
                            .fill(p.primary_btn)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(yes_btn).clicked() {
                                do_clear_all = true;
                            }

                            let cancel_btn =
                                egui::Button::new(rt_semibold("Batal", 12.2, p.on_surface))
                                    .fill(p.surface_container)
                                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(cancel_btn).clicked() {
                                do_confirm_cancel = true;
                            }
                        } else {
                            let clear_btn = egui::Button::new(rt_semibold(
                                "Hapus Semua File",
                                12.2,
                                p.on_primary_btn,
                            ))
                            .fill(if count > 0 {
                                p.primary_btn
                            } else {
                                Color32::from_rgba_unmultiplied(
                                    p.primary_btn.r(),
                                    p.primary_btn.g(),
                                    p.primary_btn.b(),
                                    110,
                                )
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add_enabled(count > 0, clear_btn).clicked() {
                                do_confirm_open = true;
                            }
                        }
                    };

                    if max_w >= 820.0 {
                        ui.horizontal(|ui| {
                            render_metrics(ui);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if self.confirm_clear_all {
                                    let cancel_btn = egui::Button::new(rt_semibold(
                                        "Batal",
                                        12.2,
                                        p.on_surface,
                                    ))
                                    .fill(p.surface_container)
                                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(0.0, 34.0));
                                    if ui.add(cancel_btn).clicked() {
                                        do_confirm_cancel = true;
                                    }

                                    let yes_btn = egui::Button::new(rt_semibold(
                                        "Ya, Hapus Semua",
                                        12.2,
                                        p.on_primary_btn,
                                    ))
                                    .fill(p.primary_btn)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(0.0, 34.0));
                                    if ui.add(yes_btn).clicked() {
                                        do_clear_all = true;
                                    }
                                } else {
                                    let clear_btn = egui::Button::new(rt_semibold(
                                        "Hapus Semua File",
                                        12.2,
                                        p.on_primary_btn,
                                    ))
                                    .fill(if count > 0 {
                                        p.primary_btn
                                    } else {
                                        Color32::from_rgba_unmultiplied(
                                            p.primary_btn.r(),
                                            p.primary_btn.g(),
                                            p.primary_btn.b(),
                                            110,
                                        )
                                    })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(0.0, 34.0));
                                    if ui.add_enabled(count > 0, clear_btn).clicked() {
                                        do_confirm_open = true;
                                    }
                                }

                                let exp_btn = egui::Button::new(rt_semibold(
                                    "Buka di Explorer",
                                    12.2,
                                    p.on_surface,
                                ))
                                .fill(p.subtle_bg(dark))
                                .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(0.0, 34.0));
                                if ui.add(exp_btn).clicked() {
                                    do_explorer = true;
                                }

                                let ref_btn =
                                    egui::Button::new(rt_semibold("Refresh", 12.2, p.on_surface))
                                        .fill(p.subtle_bg(dark))
                                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(Vec2::new(0.0, 34.0));
                                if ui.add(ref_btn).clicked() {
                                    do_refresh = true;
                                }
                            });
                        });
                    } else {
                        render_metrics(ui);
                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            render_actions(ui);
                        });
                    }

                    if do_refresh {
                        self.refresh_output_files();
                        self.output_folder_msg = None;
                        self.confirm_clear_all = false;
                    }
                    if do_explorer {
                        open_in_os(&self.output_dir);
                    }
                    if do_confirm_open {
                        self.confirm_clear_all = true;
                    }
                    if do_confirm_cancel {
                        self.confirm_clear_all = false;
                    }
                    if do_clear_all {
                        match pdf_ops::clear_output_dir(&self.output_dir) {
                            Ok(n) => {
                                self.output_folder_msg =
                                    Some(format!("Berhasil menghapus {n} file."));
                                self.refresh_output_files();
                            }
                            Err(e) => {
                                self.output_folder_msg = Some(e);
                            }
                        }
                        self.confirm_clear_all = false;
                    }

                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!("Lokasi aman: {}", self.output_dir.display()))
                            .monospace()
                            .size(11.5)
                            .color(p.on_surface_variant),
                    );

                    if let Some(msg) = &self.output_folder_msg {
                        ui.add_space(8.0);
                        egui::Frame::new()
                            .fill(p.secondary_container)
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(38, 150, 86, 65),
                            ))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(msg)
                                        .size(12.5)
                                        .strong()
                                        .color(p.on_secondary_container),
                                );
                            });
                    }
                });

                ui.add_space(20.0);

                // 2. Saved PDF Files Table Card (matching Stitch table-standard)
                egui::Frame::new()
                    .fill(p.surface_container_lowest)
                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_width(max_w);

                        let inner_tbl_w = (max_w - 40.0).max(240.0);
                        let col_num_w = 40.0;
                        let col_size_w = 110.0;
                        let col_act_w = 156.0;
                        let col_name_w =
                            (inner_tbl_w - col_num_w - col_size_w - col_act_w - 24.0).max(160.0);

                        egui::Frame::new()
                            .fill(p.subtle_bg(dark))
                            .corner_radius(CornerRadius {
                                nw: 12,
                                ne: 12,
                                sw: 0,
                                se: 0,
                            })
                            .inner_margin(egui::Margin::symmetric(20, 12))
                            .show(ui, |ui| {
                                ui.set_width(inner_tbl_w);
                                ui.horizontal(|ui| {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(col_num_w, 18.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_width(col_num_w);
                                            ui.label(rt_semibold("#", 12.0, p.on_surface_variant));
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(col_name_w, 18.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_width(col_name_w);
                                            ui.label(rt_semibold(
                                                "Nama File PDF (Terbaru di Atas)",
                                                12.0,
                                                p.on_surface_variant,
                                            ));
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(col_size_w, 18.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_width(col_size_w);
                                            ui.label(rt_semibold(
                                                "Ukuran",
                                                12.0,
                                                p.on_surface_variant,
                                            ));
                                        },
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(rt_semibold(
                                                "Aksi",
                                                12.0,
                                                p.on_surface_variant,
                                            ));
                                        },
                                    );
                                });
                            });

                        let (hdr_div, _) = ui.allocate_exact_size(
                            Vec2::new(max_w, 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(hdr_div, 0.0, p.outline_variant);

                        if self.output_files.is_empty() {
                            egui::Frame::new()
                                .inner_margin(egui::Margin::symmetric(20, 36))
                                .show(ui, |ui| {
                                    ui.set_width(inner_tbl_w);
                                    ui.vertical_centered(|ui| {
                                        ui.label(rt_body(
                                            "Folder output masih kosong. Semua hasil PDF yang Anda proses akan otomatis disimpan di sini.",
                                            13.0,
                                            p.on_surface_variant,
                                        ));
                                    });
                                });
                        } else {
                            let mut to_delete: Option<PathBuf> = None;
                            let mut to_open: Option<PathBuf> = None;
                            let len = self.output_files.len();

                            for (idx, item) in self.output_files.iter().enumerate() {
                                egui::Frame::new()
                                    .inner_margin(egui::Margin::symmetric(20, 14))
                                    .show(ui, |ui| {
                                        ui.set_width(inner_tbl_w);
                                        ui.horizontal(|ui| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(col_num_w, 38.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.label(rt_mono_bold(
                                                        format!("{}", idx + 1),
                                                        12.5,
                                                        p.on_surface_variant,
                                                    ));
                                                },
                                            );

                                            ui.allocate_ui_with_layout(
                                                Vec2::new(col_name_w, 38.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.set_width(col_name_w);
                                                    let (ic_r, _) = ui.allocate_exact_size(
                                                        Vec2::splat(32.0),
                                                        egui::Sense::hover(),
                                                    );
                                                    ui.painter().rect_filled(
                                                        ic_r,
                                                        CornerRadius::same(6),
                                                        p.primary_container,
                                                    );
                                                    ui.painter().text(
                                                        ic_r.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        "PDF",
                                                        font_mono_bold(9.5),
                                                        p.on_primary_container,
                                                    );
                                                    ui.add_space(6.0);
                                                    ui.vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 2.0;
                                                        ui.label(rt_semibold(
                                                            truncate_str(&item.name, 54),
                                                            13.5,
                                                            p.on_surface,
                                                        ));
                                                        ui.label(rt_body(
                                                            format_relative_time(item.modified),
                                                            11.5,
                                                            p.on_surface_variant,
                                                        ));
                                                    });
                                                },
                                            );

                                            ui.allocate_ui_with_layout(
                                                Vec2::new(col_size_w, 38.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.label(rt_mono_bold(
                                                        pdf_ops::format_bytes(item.size_bytes),
                                                        12.0,
                                                        p.on_surface_variant,
                                                    ));
                                                },
                                            );

                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let del_btn = egui::Button::new(rt_semibold(
                                                        "Hapus",
                                                        12.0,
                                                        p.on_error_container,
                                                    ))
                                                    .fill(p.error_container)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::same(8))
                                                    .min_size(Vec2::new(66.0, 32.0));
                                                    if ui.add(del_btn).clicked() {
                                                        to_delete = Some(item.path.clone());
                                                    }

                                                    let open_btn = egui::Button::new(rt_semibold(
                                                        "Buka",
                                                        12.0,
                                                        p.on_surface,
                                                    ))
                                                    .fill(p.subtle_bg(dark))
                                                    .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                                    .corner_radius(CornerRadius::same(8))
                                                    .min_size(Vec2::new(64.0, 32.0));
                                                    if ui.add(open_btn).clicked() {
                                                        to_open = Some(item.path.clone());
                                                    }
                                                },
                                            );
                                        });
                                    });

                                if idx + 1 < len {
                                    let (row_div, _) = ui.allocate_exact_size(
                                        Vec2::new(max_w, 1.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(row_div, 0.0, p.outline_variant);
                                }
                            }

                            if let Some(path) = to_open {
                                open_in_os(&path);
                            }
                            if let Some(path) = to_delete {
                                match pdf_ops::delete_output_file_in_dir(&self.output_dir, &path) {
                                    Ok(()) => {
                                        self.output_folder_msg = Some(
                                            "File berhasil dihapus dengan aman.".to_string(),
                                        );
                                        self.refresh_output_files();
                                    }
                                    Err(e) => {
                                        self.output_folder_msg = Some(e);
                                    }
                                }
                            }
                        }
                    });
            });
        });
    }

    fn render_status_banner(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let mut open_folder_view = false;
        let mut delete_path: Option<PathBuf> = None;

        match &self.status {
            JobStatus::Idle => {}
            JobStatus::Running(msg) => {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(43, 124, 233, 22))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(43, 124, 233, 110),
                    ))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(msg).strong().color(p.on_surface));
                        });
                    });
            }
            JobStatus::Success {
                message,
                open_target,
                is_dir,
            } => {
                egui::Frame::new()
                    .fill(p.secondary_container)
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(38, 150, 86, 70),
                    ))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (chk_r, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                            ui.painter().circle_filled(chk_r.center(), 7.5, p.secondary);
                            ui.painter().text(
                                chk_r.center(),
                                egui::Align2::CENTER_CENTER,
                                "✓",
                                FontId::proportional(10.5),
                                p.on_secondary,
                            );
                            ui.label(
                                RichText::new("Berhasil Disimpan!")
                                    .size(14.5)
                                    .strong()
                                    .color(p.on_secondary_container),
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(message)
                                .monospace()
                                .size(11.5)
                                .color(p.on_secondary_container),
                        );
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if !*is_dir {
                                let open_pdf = egui::Button::new(
                                    RichText::new("Buka File PDF")
                                        .size(12.0)
                                        .strong()
                                        .color(p.on_secondary),
                                )
                                .fill(p.secondary)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(0.0, 30.0));
                                if ui.add(open_pdf).clicked() {
                                    open_in_os(open_target);
                                }
                            }
                            let view_dir = egui::Button::new(
                                RichText::new("Lihat Folder Output")
                                    .size(12.0)
                                    .strong()
                                    .color(p.on_secondary_container),
                            )
                            .fill(p.surface_container_lowest)
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(38, 150, 86, 80),
                            ))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(0.0, 30.0));
                            if ui.add(view_dir).clicked() {
                                open_folder_view = true;
                            }
                            let exp_btn = egui::Button::new(
                                RichText::new("Buka di Explorer")
                                    .size(12.0)
                                    .strong()
                                    .color(p.on_secondary_container),
                            )
                            .fill(p.surface_container_lowest)
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(38, 150, 86, 80),
                            ))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(0.0, 30.0));
                            if ui.add(exp_btn).clicked() {
                                if *is_dir {
                                    open_in_os(open_target);
                                } else {
                                    reveal_in_explorer(open_target);
                                }
                            }
                            if !*is_dir && open_target.exists() {
                                let del_btn = egui::Button::new(
                                    RichText::new("Hapus File Ini")
                                        .size(12.0)
                                        .strong()
                                        .color(p.on_error_container),
                                )
                                .fill(p.error_container)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(0.0, 30.0));
                                if ui.add(del_btn).clicked() {
                                    delete_path = Some(open_target.clone());
                                }
                            }
                        });
                    });
            }
            JobStatus::Error(err) => {
                egui::Frame::new()
                    .fill(p.error_container)
                    .stroke(Stroke::new(1.0_f32, p.primary))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(err)
                                .size(12.5)
                                .color(p.on_error_container)
                                .strong(),
                        );
                    });
            }
        }

        if let Some(path) = delete_path {
            match pdf_ops::delete_output_file_in_dir(&self.output_dir, &path) {
                Ok(()) => {
                    self.refresh_output_files();
                    self.status = JobStatus::Idle;
                }
                Err(e) => {
                    self.status = JobStatus::Error(e);
                }
            }
        }
        if open_folder_view {
            self.open_output_folder_view();
        }
    }
}

/// Draws a miniature PDF page thumbnail card styled after Stitch's preview cards.
#[allow(clippy::too_many_arguments)]
fn draw_page_thumb_card(
    ui: &mut egui::Ui,
    dark_mode: bool,
    page: &PagePreview,
    extra_rotation: i64,
    top_label: &str,
    status_badge: &str,
    footer_note: Option<&str>,
    accent: Color32,
    dimmed: bool,
    clickable: bool,
) -> bool {
    let p = ThemePalette::from_dark(dark_mode);
    let total_rot = (page.rotation + extra_rotation).rem_euclid(360);
    let (eff_w, eff_h) = if total_rot == 90 || total_rot == 270 {
        (page.height_pt, page.width_pt)
    } else {
        (page.width_pt, page.height_pt)
    };
    let is_landscape = eff_w > eff_h * 1.05;
    let card_size = if is_landscape {
        Vec2::new(142.0, 126.0)
    } else {
        Vec2::new(124.0, 160.0)
    };

    let sense = if clickable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(card_size, sense);

    let outer_bg = if dimmed {
        if dark_mode {
            Color32::from_rgb(38, 28, 34)
        } else {
            Color32::from_rgb(252, 244, 244)
        }
    } else {
        p.subtle_bg(dark_mode)
    };

    let is_status_highlight = matches!(status_badge, "HAPUS" | "SIMPAN" | "EKSTRAK");
    let outer_stroke = if resp.hovered() && clickable {
        Stroke::new(1.8_f32, accent)
    } else if is_status_highlight {
        Stroke::new(1.4_f32, accent)
    } else {
        Stroke::new(1.0_f32, p.outline_variant)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        outer_bg,
        outer_stroke,
        egui::StrokeKind::Inside,
    );

    // Header row: colored source dot + top_label on left, mini badge pill on right
    let header_y = rect.top() + 14.0;
    ui.painter()
        .circle_filled(Pos2::new(rect.left() + 12.0, header_y), 3.5, accent);
    ui.painter().text(
        Pos2::new(rect.left() + 20.0, header_y),
        egui::Align2::LEFT_CENTER,
        top_label,
        FontId::monospace(10.5),
        p.on_surface,
    );

    let (badge_bg, badge_fg) = if is_status_highlight {
        (accent, Color32::WHITE)
    } else {
        (
            if dark_mode {
                p.surface_container_high
            } else {
                p.surface_container
            },
            p.on_surface_variant,
        )
    };
    let badge_galley = ui.painter().layout_no_wrap(
        status_badge.to_string(),
        FontId::monospace(9.0),
        badge_fg,
    );
    let badge_w = badge_galley.size().x + 8.0;
    let badge_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 8.0 - badge_w, rect.top() + 7.0),
        Vec2::new(badge_w, 15.0),
    );
    ui.painter()
        .rect_filled(badge_rect, CornerRadius::same(4), badge_bg);
    ui.painter().text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        status_badge,
        FontId::monospace(9.0),
        badge_fg,
    );

    // Inner miniature paper sheet
    let foot_space = if footer_note.is_some() { 18.0 } else { 8.0 };
    let paper_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top() + 26.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - foot_space),
    );
    ui.painter().rect(
        paper_rect,
        CornerRadius::same(6),
        p.surface_container_lowest,
        Stroke::new(1.0_f32, p.outline_variant),
        egui::StrokeKind::Inside,
    );

    // Subtle decorative header bars at top of miniature page
    let bar_x = paper_rect.left() + 8.0;
    let bar_w = (paper_rect.width() - 16.0).max(16.0);
    let bar_y1 = paper_rect.top() + 8.0;
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(bar_x, bar_y1), Vec2::new(bar_w * 0.72, 4.0)),
        2.0,
        Color32::from_rgba_unmultiplied(p.on_surface.r(), p.on_surface.g(), p.on_surface.b(), 150),
    );
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(bar_x, bar_y1 + 7.0), Vec2::new(bar_w * 0.45, 3.0)),
        1.5,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 145),
    );

    // Body snippet or placeholder lines
    let body_rect = Rect::from_min_max(
        Pos2::new(paper_rect.left() + 8.0, bar_y1 + 15.0),
        Pos2::new(paper_rect.right() - 8.0, paper_rect.bottom() - 6.0),
    );
    if !page.snippet.is_empty() {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
        child.set_clip_rect(body_rect);
        let text_col = if dimmed {
            p.outline
        } else {
            p.on_surface_variant
        };
        child.label(RichText::new(&page.snippet).size(9.5).color(text_col));
    } else {
        for i in 0..4 {
            let y = body_rect.top() + 3.0 + i as f32 * 10.0;
            if y + 3.0 > body_rect.bottom() {
                break;
            }
            let w = body_rect.width() * if i == 3 { 0.55 } else { 0.88 };
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(body_rect.left(), y), Vec2::new(w, 3.5)),
                1.5,
                p.surface_container_high,
            );
        }
    }

    // Optional footer note (source filename)
    if let Some(foot) = footer_note {
        ui.painter().text(
            Pos2::new(rect.center().x, rect.bottom() - 9.0),
            egui::Align2::CENTER_CENTER,
            foot,
            FontId::proportional(9.5),
            p.on_surface_variant,
        );
    }

    if clickable && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    clickable && resp.clicked()
}

fn render_size_limit_bar(ui: &mut egui::Ui, bytes: u64, p: &ThemePalette) {
    let ratio = (bytes as f32 / MAX_FILE_SIZE_BYTES as f32).clamp(0.0, 1.0);
    let pct = ((bytes as f64 / MAX_FILE_SIZE_BYTES as f64) * 100.0).round() as u64;
    let over = bytes > MAX_FILE_SIZE_BYTES;
    let bar_color = if over {
        p.primary
    } else if ratio > 0.8 {
        Color32::from_rgb(235, 130, 30)
    } else {
        p.secondary
    };

    ui.horizontal(|ui| {
        ui.label(rt_semibold("Kapasitas Gabungan", 11.5, p.on_surface_variant));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(rt_mono_bold(
                format!(
                    "{} / {} ({}%)",
                    pdf_ops::format_bytes(bytes),
                    pdf_ops::format_bytes(MAX_FILE_SIZE_BYTES),
                    pct
                ),
                11.5,
                if over { p.primary } else { p.on_surface_variant },
            ));
        });
    });
    ui.add_space(5.0);
    let (track_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(track_rect, CornerRadius::same(4), p.surface_container);
    if ratio > 0.0 {
        let fill_w = (track_rect.width() * ratio).max(6.0);
        let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_rect.height()));
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(4), bar_color);
    }
}

#[derive(Clone, Copy)]
enum PillIcon {
    Shield,
    Limit,
}

#[derive(Clone, Copy)]
enum FeatureIcon {
    Lock,
    Eye,
    Offline,
    Folder,
}

fn pill_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_semibold(11.5), fg);
    let size = Vec2::new(galley.size().x + 20.0, 24.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), bg);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font_semibold(11.5),
        fg,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_badge_box(
    ui: &mut egui::Ui,
    text: &str,
    bg: Color32,
    fg: Color32,
    border: Option<Color32>,
    radius: u8,
    height: f32,
    font_size: f32,
    bold_mono: bool,
) {
    let font = if bold_mono {
        font_mono_bold(font_size)
    } else {
        FontId::monospace(font_size)
    };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), fg);
    let size = Vec2::new(galley.size().x + 18.0, height);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let stroke = border
        .map(|c| Stroke::new(1.0_f32, c))
        .unwrap_or(Stroke::NONE);
    ui.painter().rect(
        rect,
        CornerRadius::same(radius),
        bg,
        stroke,
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), egui::Align2::CENTER_CENTER, text, font, fg);
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_badge(
    ui: &mut egui::Ui,
    icon: PillIcon,
    text: &str,
    bg: Color32,
    fg: Color32,
    icon_color: Color32,
    border: Color32,
) {
    let font = font_semibold(11.8);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), fg);
    let height = 28.0;
    let width = 12.0 + 14.0 + 6.0 + galley.size().x + 12.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());

    ui.painter().rect(
        rect,
        CornerRadius::same(14),
        bg,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    let icon_center = Pos2::new(rect.left() + 18.0, rect.center().y);
    let s = Stroke::new(1.4_f32, icon_color);
    match icon {
        PillIcon::Shield => {
            let pts = vec![
                Pos2::new(icon_center.x, icon_center.y - 5.5),
                Pos2::new(icon_center.x + 5.0, icon_center.y - 3.5),
                Pos2::new(icon_center.x + 4.2, icon_center.y + 2.2),
                Pos2::new(icon_center.x, icon_center.y + 5.5),
                Pos2::new(icon_center.x - 4.2, icon_center.y + 2.2),
                Pos2::new(icon_center.x - 5.0, icon_center.y - 3.5),
            ];
            ui.painter()
                .add(egui::Shape::closed_line(pts, s));
            ui.painter().line_segment(
                [
                    Pos2::new(icon_center.x - 2.2, icon_center.y + 0.2),
                    Pos2::new(icon_center.x - 0.5, icon_center.y + 2.0),
                ],
                s,
            );
            ui.painter().line_segment(
                [
                    Pos2::new(icon_center.x - 0.5, icon_center.y + 2.0),
                    Pos2::new(icon_center.x + 2.6, icon_center.y - 1.6),
                ],
                s,
            );
        }
        PillIcon::Limit => {
            let box_r = Rect::from_center_size(icon_center, Vec2::new(11.0, 9.0));
            ui.painter()
                .rect_stroke(box_r, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            ui.painter().line_segment(
                [
                    Pos2::new(box_r.left() + 2.5, box_r.center().y),
                    Pos2::new(box_r.right() - 2.5, box_r.center().y),
                ],
                s,
            );
        }
    }

    ui.painter().text(
        Pos2::new(rect.left() + 31.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        fg,
    );
}

fn vertical_divider(ui: &mut egui::Ui, height: f32, color: Color32) {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, height), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, color);
    ui.add_space(4.0);
}

fn nav_back_button(ui: &mut egui::Ui, enabled: bool, dark_mode: bool, p: &ThemePalette) -> bool {
    let font = font_semibold(12.5);
    let text = "Kembali";
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), p.on_surface);
    let size = Vec2::new(12.0 + 14.0 + 6.0 + galley.size().x + 14.0, 34.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && resp.hovered();

    let bg = if hovered {
        if dark_mode {
            p.surface_container_high
        } else {
            p.surface_container
        }
    } else {
        p.subtle_bg(dark_mode)
    };
    let border = if hovered { p.outline } else { p.outline_variant };
    let fg = if enabled {
        p.on_surface
    } else {
        p.on_surface_variant
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    let ac = Pos2::new(rect.left() + 18.0, rect.center().y);
    let s = Stroke::new(1.6_f32, fg);
    ui.painter()
        .line_segment([Pos2::new(ac.x + 4.5, ac.y), Pos2::new(ac.x - 4.0, ac.y)], s);
    ui.painter().line_segment(
        [Pos2::new(ac.x - 0.5, ac.y - 3.8), Pos2::new(ac.x - 4.0, ac.y)],
        s,
    );
    ui.painter().line_segment(
        [Pos2::new(ac.x - 0.5, ac.y + 3.8), Pos2::new(ac.x - 4.0, ac.y)],
        s,
    );

    ui.painter().text(
        Pos2::new(rect.left() + 31.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        fg,
    );

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

fn theme_toggle_button(
    ui: &mut egui::Ui,
    dark_mode: bool,
    p: &ThemePalette,
    show_label: bool,
) -> bool {
    let font = font_semibold(12.2);
    let label = if dark_mode { "Terang" } else { "Gelap" };
    let label_w = if show_label {
        ui.painter()
            .layout_no_wrap(label.to_string(), font.clone(), p.on_surface)
            .size()
            .x
    } else {
        0.0
    };
    let width = if show_label {
        12.0 + 16.0 + 6.0 + label_w + 13.0
    } else {
        36.0
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), egui::Sense::click());
    let hovered = resp.hovered();

    let bg = if hovered {
        if dark_mode {
            p.surface_container_high
        } else {
            p.surface_container
        }
    } else {
        p.subtle_bg(dark_mode)
    };
    let border = if hovered { p.outline } else { p.outline_variant };
    let fg = if hovered {
        p.on_surface
    } else {
        p.on_surface_variant
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    let ic = if show_label {
        Pos2::new(rect.left() + 20.0, rect.center().y)
    } else {
        rect.center()
    };
    let s = Stroke::new(1.5_f32, fg);
    if dark_mode {
        ui.painter().circle_stroke(ic, 3.8, s);
        for i in 0..8 {
            let a = (i as f32) * std::f32::consts::FRAC_PI_4;
            let p1 = Pos2::new(ic.x + a.cos() * 5.8, ic.y + a.sin() * 5.8);
            let p2 = Pos2::new(ic.x + a.cos() * 7.6, ic.y + a.sin() * 7.6);
            ui.painter().line_segment([p1, p2], Stroke::new(1.3_f32, fg));
        }
    } else {
        // Crescent moon drawn via outer ring + cutout mask matching button bg
        ui.painter().circle_filled(ic, 6.2, fg);
        ui.painter()
            .circle_filled(Pos2::new(ic.x + 2.8, ic.y - 2.0), 5.2, bg);
    }

    if show_label {
        ui.painter().text(
            Pos2::new(rect.left() + 33.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn folder_output_nav_button(
    ui: &mut egui::Ui,
    count: usize,
    active: bool,
    dark_mode: bool,
    p: &ThemePalette,
) -> bool {
    let label = "Folder Output";
    let count_str = count.to_string();
    let label_font = font_semibold(12.4);
    let badge_font = font_mono_bold(10.5);

    let label_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), label_font.clone(), p.on_surface)
        .size()
        .x;
    let count_w = ui
        .painter()
        .layout_no_wrap(count_str.clone(), badge_font.clone(), Color32::WHITE)
        .size()
        .x;
    let badge_w = (count_w + 10.0).max(20.0);
    let total_w = 12.0 + 16.0 + 7.0 + label_w + 8.0 + badge_w + 10.0;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 34.0), egui::Sense::click());
    let hovered = resp.hovered();

    let bg = if active {
        p.primary_btn
    } else if hovered {
        if dark_mode {
            p.surface_container_high
        } else {
            p.surface_container
        }
    } else {
        p.subtle_bg(dark_mode)
    };
    let fg = if active { p.on_primary_btn } else { p.on_surface };
    let icon_col = if active {
        Color32::WHITE
    } else {
        p.on_surface_variant
    };
    let border = if active {
        Stroke::NONE
    } else if hovered {
        Stroke::new(1.0_f32, p.outline)
    } else {
        Stroke::new(1.0_f32, p.outline_variant)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        border,
        egui::StrokeKind::Inside,
    );

    // Explicit left-to-right coordinates immune to parent right_to_left layout
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 20.0, rect.center().y),
        Vec2::splat(15.0),
    );
    paint_folder_icon(ui.painter(), icon_rect, icon_col);

    let text_x = rect.left() + 35.0;
    ui.painter().text(
        Pos2::new(text_x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        label_font,
        fg,
    );

    let badge_rect = Rect::from_min_size(
        Pos2::new(text_x + label_w + 8.0, rect.center().y - 10.0),
        Vec2::new(badge_w, 20.0),
    );
    ui.painter().rect_filled(
        badge_rect,
        CornerRadius::same(10),
        if active { Color32::WHITE } else { p.primary_btn },
    );
    ui.painter().text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        &count_str,
        badge_font,
        if active { p.primary_btn } else { Color32::WHITE },
    );

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn paint_folder_icon(painter: &egui::Painter, r: Rect, color: Color32) {
    let size = r.width();
    let s = Stroke::new(1.4_f32, color);
    let body = Rect::from_min_max(
        Pos2::new(r.left() + 1.0, r.top() + size * 0.28),
        Pos2::new(r.right() - 1.0, r.bottom() - 1.5),
    );
    painter.rect_stroke(body, CornerRadius::same(2), s, egui::StrokeKind::Inside);
    let tab = Rect::from_min_max(
        Pos2::new(r.left() + 1.0, r.top() + size * 0.12),
        Pos2::new(r.left() + size * 0.48, r.top() + size * 0.32),
    );
    painter.rect_filled(tab, CornerRadius::same(1), color);
}

fn draw_small_folder_icon(ui: &mut egui::Ui, size: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_folder_icon(ui.painter(), r, color);
}

fn draw_feature_icon(painter: &egui::Painter, rect: Rect, icon: FeatureIcon, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.5_f32, color);
    match icon {
        FeatureIcon::Lock => {
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + 2.2), Vec2::new(10.0, 7.2));
            painter.rect_stroke(body, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            let shackle = Rect::from_min_max(
                Pos2::new(c.x - 2.8, c.y - 5.2),
                Pos2::new(c.x + 2.8, c.y - 1.0),
            );
            painter.rect_stroke(
                shackle,
                CornerRadius {
                    nw: 3,
                    ne: 3,
                    sw: 0,
                    se: 0,
                },
                s,
                egui::StrokeKind::Inside,
            );
        }
        FeatureIcon::Eye => {
            let outer = Rect::from_center_size(c, Vec2::new(13.0, 8.0));
            painter.rect_stroke(outer, CornerRadius::same(4), s, egui::StrokeKind::Inside);
            painter.circle_filled(c, 2.2, color);
        }
        FeatureIcon::Offline => {
            let pts = [
                Pos2::new(c.x + 1.2, c.y - 6.0),
                Pos2::new(c.x - 4.2, c.y + 0.5),
                Pos2::new(c.x + 0.5, c.y + 0.5),
                Pos2::new(c.x - 1.2, c.y + 6.0),
                Pos2::new(c.x + 4.2, c.y - 0.5),
                Pos2::new(c.x - 0.5, c.y - 0.5),
            ];
            painter.line_segment([pts[0], pts[1]], s);
            painter.line_segment([pts[1], pts[2]], s);
            painter.line_segment([pts[2], pts[3]], s);
            painter.line_segment([pts[3], pts[4]], s);
            painter.line_segment([pts[4], pts[5]], s);
        }
        FeatureIcon::Folder => {
            paint_folder_icon(painter, rect.shrink(1.0), color);
        }
    }
}

fn draw_doc_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let doc = Rect::from_center_size(c, Vec2::new(15.0, 19.0));
    painter.rect_stroke(
        doc,
        CornerRadius::same(2),
        Stroke::new(1.6_f32, color),
        egui::StrokeKind::Inside,
    );
    for i in 0..3 {
        let y = doc.top() + 6.0 + i as f32 * 4.0;
        painter.line_segment(
            [Pos2::new(doc.left() + 3.5, y), Pos2::new(doc.right() - 3.5, y)],
            Stroke::new(1.3_f32, color),
        );
    }
}

fn draw_drive_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let box_r = Rect::from_center_size(c, Vec2::new(18.0, 13.0));
    painter.rect_stroke(
        box_r,
        CornerRadius::same(3),
        Stroke::new(1.6_f32, color),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(box_r.left() + 2.0, c.y + 1.5),
            Pos2::new(box_r.right() - 2.0, c.y + 1.5),
        ],
        Stroke::new(1.2_f32, color),
    );
    painter.circle_filled(Pos2::new(box_r.right() - 4.5, box_r.bottom() - 3.5), 1.5, color);
}

/// Crisp geometric vector icons for all 12 PDF tools (zero missing glyphs).
fn draw_tool_icon(painter: &egui::Painter, rect: Rect, tool: Tool, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.8_f32, color);
    match tool {
        Tool::Merge => {
            painter.line_segment([Pos2::new(c.x - 6.0, c.y + 6.0), Pos2::new(c.x, c.y)], s);
            painter.line_segment([Pos2::new(c.x + 6.0, c.y + 6.0), Pos2::new(c.x, c.y)], s);
            painter.line_segment([Pos2::new(c.x, c.y), Pos2::new(c.x, c.y - 7.0)], s);
            painter.line_segment([Pos2::new(c.x - 3.5, c.y - 3.5), Pos2::new(c.x, c.y - 7.0)], s);
            painter.line_segment([Pos2::new(c.x + 3.5, c.y - 3.5), Pos2::new(c.x, c.y - 7.0)], s);
        }
        Tool::Split => {
            painter.line_segment([Pos2::new(c.x, c.y + 7.0), Pos2::new(c.x, c.y)], s);
            painter.line_segment([Pos2::new(c.x, c.y), Pos2::new(c.x - 6.0, c.y - 6.0)], s);
            painter.line_segment([Pos2::new(c.x, c.y), Pos2::new(c.x + 6.0, c.y - 6.0)], s);
            painter.line_segment([Pos2::new(c.x - 6.0, c.y - 6.0), Pos2::new(c.x - 2.0, c.y - 6.0)], s);
            painter.line_segment([Pos2::new(c.x + 6.0, c.y - 6.0), Pos2::new(c.x + 2.0, c.y - 6.0)], s);
        }
        Tool::Compress => {
            painter.line_segment([Pos2::new(c.x - 7.0, c.y - 1.5), Pos2::new(c.x + 7.0, c.y - 1.5)], s);
            painter.line_segment([Pos2::new(c.x - 7.0, c.y + 1.5), Pos2::new(c.x + 7.0, c.y + 1.5)], s);
            painter.line_segment([Pos2::new(c.x, c.y - 8.0), Pos2::new(c.x, c.y - 3.5)], s);
            painter.line_segment([Pos2::new(c.x, c.y + 8.0), Pos2::new(c.x, c.y + 3.5)], s);
        }
        Tool::RemovePages => {
            let box_r = Rect::from_center_size(Pos2::new(c.x, c.y + 1.5), Vec2::new(12.0, 12.0));
            painter.rect_stroke(box_r, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - 8.0, c.y - 5.5), Pos2::new(c.x + 8.0, c.y - 5.5)], s);
            painter.line_segment([Pos2::new(c.x - 3.0, c.y - 1.0), Pos2::new(c.x + 3.0, c.y + 5.0)], s);
            painter.line_segment([Pos2::new(c.x + 3.0, c.y - 1.0), Pos2::new(c.x - 3.0, c.y + 5.0)], s);
        }
        Tool::ExtractPages => {
            let back = Rect::from_center_size(Pos2::new(c.x - 2.5, c.y - 1.5), Vec2::new(11.0, 14.0));
            let front = Rect::from_center_size(Pos2::new(c.x + 2.5, c.y + 1.5), Vec2::new(11.0, 14.0));
            painter.rect_stroke(back, CornerRadius::same(2), Stroke::new(1.4_f32, color), egui::StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(2), s, egui::StrokeKind::Inside);
        }
        Tool::ReorderPages => {
            painter.line_segment([Pos2::new(c.x - 4.0, c.y + 6.0), Pos2::new(c.x - 4.0, c.y - 6.0)], s);
            painter.line_segment([Pos2::new(c.x - 7.0, c.y - 3.0), Pos2::new(c.x - 4.0, c.y - 6.0)], s);
            painter.line_segment([Pos2::new(c.x + 4.0, c.y - 6.0), Pos2::new(c.x + 4.0, c.y + 6.0)], s);
            painter.line_segment([Pos2::new(c.x + 7.0, c.y + 3.0), Pos2::new(c.x + 4.0, c.y + 6.0)], s);
        }
        Tool::Rotate => {
            painter.circle_stroke(c, 6.5, s);
            painter.line_segment([Pos2::new(c.x + 4.0, c.y - 7.0), Pos2::new(c.x + 7.0, c.y - 2.0)], s);
            painter.line_segment([Pos2::new(c.x + 2.0, c.y - 2.0), Pos2::new(c.x + 7.0, c.y - 2.0)], s);
        }
        Tool::PageNumbers => {
            painter.text(c, egui::Align2::CENTER_CENTER, "#", FontId::monospace(18.0), color);
        }
        Tool::Watermark => {
            let box_r = Rect::from_center_size(c, Vec2::new(18.0, 14.0));
            painter.rect_stroke(box_r, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            let stamp = Rect::from_min_max(
                Pos2::new(c.x - 1.0, c.y),
                Pos2::new(box_r.right() - 2.5, box_r.bottom() - 2.5),
            );
            painter.rect_filled(stamp, CornerRadius::same(1), color);
        }
        Tool::ImagesToPdf => {
            let box_r = Rect::from_center_size(c, Vec2::new(17.0, 14.0));
            painter.rect_stroke(box_r, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            painter.circle_filled(Pos2::new(c.x - 4.0, c.y - 2.5), 1.8, color);
            painter.line_segment([Pos2::new(c.x - 6.0, c.y + 5.0), Pos2::new(c.x - 1.0, c.y)], s);
            painter.line_segment([Pos2::new(c.x - 1.0, c.y), Pos2::new(c.x + 2.5, c.y + 3.0)], s);
            painter.line_segment([Pos2::new(c.x + 2.5, c.y + 3.0), Pos2::new(c.x + 6.0, c.y - 1.0)], s);
        }
        Tool::Unlock => {
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + 3.0), Vec2::new(13.0, 9.5));
            painter.rect_stroke(body, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - 3.5, c.y - 1.5), Pos2::new(c.x - 3.5, c.y - 6.0)], s);
            painter.line_segment([Pos2::new(c.x - 3.5, c.y - 6.0), Pos2::new(c.x + 3.5, c.y - 6.0)], s);
            painter.circle_filled(Pos2::new(c.x, c.y + 3.0), 1.6, color);
        }
        Tool::InfoMetadata => {
            painter.circle_stroke(c, 7.5, s);
            painter.circle_filled(Pos2::new(c.x, c.y - 3.2), 1.3, color);
            painter.line_segment([Pos2::new(c.x, c.y - 0.5), Pos2::new(c.x, c.y + 4.5)], s);
        }
    }
}

fn draw_dashed_rect(
    painter: &egui::Painter,
    rect: Rect,
    inset: f32,
    color: Color32,
    thickness: f32,
    dash: f32,
    gap: f32,
) {
    let r = rect.shrink(1.0);
    let s = Stroke::new(thickness, color);
    let step = dash + gap;
    let x0 = r.left() + inset * 0.5;
    let x1 = r.right() - inset * 0.5;
    let y0 = r.top() + inset * 0.5;
    let y1 = r.bottom() - inset * 0.5;

    let mut x = x0;
    while x < x1 {
        let end = (x + dash).min(x1);
        painter.line_segment([Pos2::new(x, r.top()), Pos2::new(end, r.top())], s);
        painter.line_segment([Pos2::new(x, r.bottom()), Pos2::new(end, r.bottom())], s);
        x += step;
    }
    let mut y = y0;
    while y < y1 {
        let end = (y + dash).min(y1);
        painter.line_segment([Pos2::new(r.left(), y), Pos2::new(r.left(), end)], s);
        painter.line_segment([Pos2::new(r.right(), y), Pos2::new(r.right(), end)], s);
        y += step;
    }
}

fn format_relative_time(modified: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(modified)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if secs < 60 {
        "Diperbarui baru saja".to_string()
    } else if secs < 3600 {
        format!("Diperbarui {} menit lalu", secs / 60)
    } else if secs < 86400 {
        format!("Diperbarui {} jam lalu", secs / 3600)
    } else {
        format!("Diperbarui {} hari lalu", secs / 86400)
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

fn card_frame(dark_mode: bool, ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let p = ThemePalette::from_dark(dark_mode);
    egui::Frame::new()
        .fill(p.surface_container_lowest)
        .stroke(Stroke::new(1.0_f32, p.outline_variant))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(20))
        .show(ui, add_contents);
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let fonts_dir = PathBuf::from(windir).join("Fonts");

    let mut try_load = |key: &str, filename: &str| -> bool {
        let path = fonts_dir.join(filename);
        if let Ok(bytes) = std::fs::read(&path) {
            fonts
                .font_data
                .insert(key.to_owned(), egui::FontData::from_owned(bytes).into());
            true
        } else {
            false
        }
    };

    let has_reg = try_load("ui_regular", "segoeui.ttf");
    let has_semi = try_load("ui_semibold", "seguisb.ttf");
    let has_bold = try_load("ui_bold", "segoeuib.ttf");
    let has_mono = try_load("mono_regular", "consola.ttf");
    let has_mono_bold = try_load("mono_bold", "consolab.ttf");
    let has_sym = try_load("ui_symbol", "seguisym.ttf");

    let base_prop = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let base_mono = fonts
        .families
        .get(&egui::FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    // Proportional (Regular UI body)
    let mut prop_list = Vec::new();
    if has_reg {
        prop_list.push("ui_regular".to_owned());
    }
    if has_sym {
        prop_list.push("ui_symbol".to_owned());
    }
    prop_list.extend(base_prop.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Proportional, prop_list);

    // SemiBold (Buttons, labels, pills, subheadings)
    let mut semi_list = Vec::new();
    if has_semi {
        semi_list.push("ui_semibold".to_owned());
    } else if has_bold {
        semi_list.push("ui_bold".to_owned());
    }
    if has_reg {
        semi_list.push("ui_regular".to_owned());
    }
    if has_sym {
        semi_list.push("ui_symbol".to_owned());
    }
    semi_list.extend(base_prop.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Name("semibold".into()), semi_list);

    // Bold (Hero display, headlines, card titles, primary CTAs)
    let mut bold_list = Vec::new();
    if has_bold {
        bold_list.push("ui_bold".to_owned());
    } else if has_semi {
        bold_list.push("ui_semibold".to_owned());
    }
    if has_reg {
        bold_list.push("ui_regular".to_owned());
    }
    if has_sym {
        bold_list.push("ui_symbol".to_owned());
    }
    bold_list.extend(base_prop.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Name("bold".into()), bold_list);

    // Monospace Regular
    let mut mono_list = Vec::new();
    if has_mono {
        mono_list.push("mono_regular".to_owned());
    }
    if has_sym {
        mono_list.push("ui_symbol".to_owned());
    }
    mono_list.extend(base_mono.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Monospace, mono_list);

    // Monospace Bold (Badges, numeric counters, page labels)
    let mut mono_bold_list = Vec::new();
    if has_mono_bold {
        mono_bold_list.push("mono_bold".to_owned());
    } else if has_mono {
        mono_bold_list.push("mono_regular".to_owned());
    }
    if has_sym {
        mono_bold_list.push("ui_symbol".to_owned());
    }
    mono_bold_list.extend(base_mono.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Name("mono_bold".into()), mono_bold_list);

    ctx.set_fonts(fonts);
}

fn font_bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}

fn font_semibold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

fn font_mono_bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("mono_bold".into()))
}

fn rt_bold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_bold(size))
        .color(color)
        .line_height(Some((size * 1.28).round()))
}

fn rt_semibold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_semibold(size))
        .color(color)
        .line_height(Some((size * 1.32).round()))
}

fn rt_body(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .size(size)
        .color(color)
        .line_height(Some((size * 1.48).round()))
}

fn rt_mono_bold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_mono_bold(size))
        .color(color)
}

fn primary_cta_button(
    ui: &mut egui::Ui,
    text: &str,
    width: f32,
    enabled: bool,
    p: &ThemePalette,
) -> bool {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), sense);
    let hovered = enabled && resp.hovered();
    let bg = if !enabled {
        Color32::from_rgba_unmultiplied(p.primary_btn.r(), p.primary_btn.g(), p.primary_btn.b(), 120)
    } else if hovered {
        BRAND_RED
    } else {
        p.primary_btn
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font_bold(14.0),
        p.on_primary_btn,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

fn secondary_full_button(
    ui: &mut egui::Ui,
    text: &str,
    width: f32,
    enabled: bool,
    dark_mode: bool,
    p: &ThemePalette,
) -> bool {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 38.0), sense);
    let hovered = enabled && resp.hovered();
    let bg = if hovered {
        if dark_mode {
            p.surface_container_high
        } else {
            p.surface_container
        }
    } else {
        p.surface_container_lowest
    };
    let border = if hovered { p.outline } else { p.outline_variant };
    let fg = if enabled {
        p.on_surface
    } else {
        p.on_surface_variant
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font_semibold(13.0),
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

#[cfg(target_os = "windows")]
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: *mut std::ffi::c_void,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> isize;
}

fn open_in_os(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        // Native ShellExecuteW avoids spawning cmd.exe from a GUI binary.
        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let file: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

fn reveal_in_explorer(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.to_string_lossy()))
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(parent) = path.parent() {
            open_in_os(parent);
        }
    }
}
