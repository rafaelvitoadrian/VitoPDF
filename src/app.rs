use crate::pdf_ops::{
    self, ImagePageSize, MAX_FILE_SIZE_BYTES, OutputFileItem, PageNumberFormat, PageNumberOptions,
    PagePreview, PdfInfo, PdfMetadata, Position, SplitMode, WatermarkOptions, WatermarkPlacement,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::SystemTime;

const BRAND_RED: Color32 = Color32::from_rgb(229, 50, 45);
const SAFE_GREEN: Color32 = Color32::from_rgb(38, 150, 86);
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
                secondary: Color32::from_rgb(31, 122, 70),
                on_secondary: Color32::WHITE,
                secondary_container: Color32::from_rgb(232, 247, 238),
                on_secondary_container: Color32::from_rgb(19, 82, 46),
                surface: Color32::from_rgb(247, 246, 244),
                surface_container_lowest: Color32::WHITE,
                surface_container_low: Color32::from_rgb(249, 248, 246),
                surface_container: Color32::from_rgb(242, 237, 234),
                surface_container_high: Color32::from_rgb(235, 227, 222),
                on_surface: Color32::from_rgb(17, 24, 39),
                on_surface_variant: Color32::from_rgb(82, 96, 117),
                outline: Color32::from_rgb(148, 163, 184),
                outline_variant: Color32::from_rgb(230, 222, 215),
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

    pub fn description(&self) -> &'static str {
        match self {
            Tool::Merge => "Satukan beberapa PDF dalam satu dokumen.",
            Tool::Split => "Bagi PDF per rentang atau jumlah halaman.",
            Tool::Compress => "Kecilkan ukuran PDF dengan kompresi lossless.",
            Tool::RemovePages => "Buang halaman yang tidak diperlukan.",
            Tool::ExtractPages => "Simpan halaman pilihan sebagai PDF baru.",
            Tool::ReorderPages => "Susun ulang atau balik urutan halaman.",
            Tool::Rotate => "Putar halaman 90°, 180°, atau 270°.",
            Tool::PageNumbers => "Atur posisi dan format nomor halaman.",
            Tool::Watermark => "Tambahkan watermark teks dengan opasitas yang bisa diatur.",
            Tool::ImagesToPdf => "Satukan JPG, PNG, BMP, dan WebP dalam PDF.",
            Tool::Unlock => "Lepas proteksi PDF dengan kata sandi yang valid.",
            Tool::InfoMetadata => "Lihat detail PDF dan edit metadatanya.",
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

#[derive(Clone)]
struct PageCard {
    info: PagePreview,
    texture: Option<egui::TextureHandle>,
}

struct FileEntry {
    path: PathBuf,
    size_bytes: u64,
    page_count: Option<usize>,
    is_encrypted: bool,
    pdf_version: Option<String>,
    pages: Vec<PageCard>,
    image_thumb: Option<(egui::TextureHandle, u32, u32)>,
}

impl FileEntry {
    fn from_path(
        path: PathBuf,
        tool: Tool,
        ctx: &egui::Context,
        thumbnail_budget: &mut usize,
    ) -> Result<(Self, Option<PdfInfo>), String> {
        let size_bytes = pdf_ops::validate_input_file_size(&path)?;
        if tool.accepts_images() {
            let image_thumb = load_image_thumbnail(&path, ctx)
                .ok_or_else(|| format!("Gambar tidak bisa dibuka: '{}'.", path.display()))?;
            return Ok((
                Self {
                    path,
                    size_bytes,
                    page_count: None,
                    is_encrypted: false,
                    pdf_version: None,
                    pages: Vec::new(),
                    image_thumb: Some(image_thumb),
                },
                None,
            ));
        }

        let bytes = pdf_ops::read_input(&path)?;
        let (info, pages) =
            pdf_ops::inspect_pdf(&bytes).map_err(|e| format!("'{}': {e}", path.display()))?;
        let limit = if tool == Tool::Unlock {
            0
        } else {
            (*thumbnail_budget).min(pages.len())
        };
        let mut renders = if limit > 0 {
            crate::preview::thumbnails(bytes, limit).into_iter()
        } else {
            Vec::new().into_iter()
        };
        let pages = pages
            .into_iter()
            .map(|page| PageCard {
                texture: renders.next().flatten().map(|raster| {
                    *thumbnail_budget -= 1;
                    texture_from_raster(ctx, raster)
                }),
                info: page,
            })
            .collect();
        let entry = Self {
            path,
            size_bytes,
            page_count: Some(info.page_count),
            is_encrypted: info.is_encrypted,
            pdf_version: Some(info.version.clone()),
            pages,
            image_thumb: None,
        };
        Ok((entry, Some(info)))
    }

    fn file_name(&self) -> String {
        self.path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string()
    }
}

pub(crate) fn texture_from_raster(
    ctx: &egui::Context,
    raster: crate::preview::Raster,
) -> egui::TextureHandle {
    let size = [usize::from(raster.width), usize::from(raster.height)];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &raster.rgba);
    ctx.load_texture("pdf_page", image, egui::TextureOptions::LINEAR)
}

fn load_image_thumbnail(
    path: &Path,
    ctx: &egui::Context,
) -> Option<(egui::TextureHandle, u32, u32)> {
    let img = pdf_ops::decode_image(path).ok()?;
    let orig_w = img.width();
    let orig_h = img.height();
    let thumb = img.thumbnail(240, 240).to_rgba8();
    let (tw, th) = thumb.dimensions();
    let color_img =
        egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], thumb.as_raw());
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
    SourcesLoaded {
        tool: Tool,
        files: Vec<FileEntry>,
        metadata: Option<PdfInfo>,
        errors: Vec<String>,
    },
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
    output_settings: bool,
    output_settings_error: Option<String>,
    output_files: Vec<OutputFileItem>,
    output_folder_msg: Option<String>,
    confirm_clear_all: bool,
    files: Vec<FileEntry>,
    status: JobStatus,
    worker_rx: Option<Receiver<WorkerResult>>,
    reader: Option<crate::reader::Reader>,
    editor: Option<crate::editor::Editor>,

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
        let output_dir = crate::settings::load_output_dir(&crate::settings::portable_base());
        let output_files = pdf_ops::list_output_files(&output_dir);
        Self {
            dark_mode: false,
            active_tool: None,
            show_output_folder: false,
            output_dir,
            output_settings: false,
            output_settings_error: None,
            output_files,
            output_folder_msg: None,
            confirm_clear_all: false,
            files: Vec::new(),
            status: JobStatus::Idle,
            worker_rx: None,
            reader: None,
            editor: None,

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
        let mut edit = false;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--dark" => self.dark_mode = true,
                "--edit" => edit = true,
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
        if edit {
            self.editor = Some(crate::editor::Editor::new(
                ctx,
                initial_files.into_iter().next(),
            ));
            return;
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
        self.reader = None;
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
        self.reader = None;
        self.show_output_folder = false;
        self.confirm_clear_all = false;
        self.files.clear();
        self.status = JobStatus::Idle;
        self.info_loaded = None;
    }

    fn is_managed_output(&self) -> bool {
        self.output_dir == pdf_ops::default_output_dir()
    }

    fn render_output_settings(&mut self, ctx: &egui::Context) {
        if !self.output_settings {
            return;
        }
        let modal = egui::Modal::new(egui::Id::new("output_settings")).show(ctx, |ui| {
            ui.heading("Folder hasil");
            ui.add(egui::Label::new(self.output_dir.display().to_string()).wrap());
            ui.weak("Folder ini dipakai untuk hasil alat PDF dan tombol Simpan salinan.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Pilih folder…").clicked()
                    && let Some(folder) = rfd::FileDialog::new()
                        .set_directory(&self.output_dir)
                        .pick_folder()
                {
                    let base = crate::settings::portable_base();
                    match crate::settings::save_output_dir(&base, &folder) {
                        Ok(()) => {
                            self.output_dir = crate::settings::load_output_dir(&base);
                            self.output_settings_error = None;
                            self.confirm_clear_all = false;
                            self.output_folder_msg = None;
                            self.refresh_output_files();
                        }
                        Err(error) => self.output_settings_error = Some(error),
                    }
                }
                if ui.button("Gunakan folder bawaan").clicked() {
                    let base = crate::settings::portable_base();
                    match crate::settings::reset_output_dir(&base) {
                        Ok(()) => {
                            self.output_dir = pdf_ops::default_output_dir();
                            self.output_settings_error = None;
                            self.confirm_clear_all = false;
                            self.output_folder_msg = None;
                            self.refresh_output_files();
                        }
                        Err(error) => self.output_settings_error = Some(error),
                    }
                }
                if ui.button("Selesai").clicked() {
                    self.output_settings = false;
                }
            });
            if let Some(error) = &self.output_settings_error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        });
        if modal.should_close() {
            self.output_settings = false;
        }
    }

    fn refresh_output_files(&mut self) {
        self.output_files = pdf_ops::list_output_files(&self.output_dir);
    }

    fn open_output_folder_view(&mut self) {
        if matches!(self.status, JobStatus::Running(_)) {
            return;
        }
        self.refresh_output_files();
        self.reader = None;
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
            let formats = if is_img {
                "JPG, PNG, BMP, atau WebP"
            } else {
                "PDF"
            };
            self.status = JobStatus::Error(format!("Pilih file berformat {formats}."));
            return;
        }

        let worker_ctx = ctx.clone();
        self.spawn_job(
            "Membaca file dan membuat pratinjau…",
            ctx.clone(),
            move || {
                let mut thumbnail_budget = 36;
                let mut files = Vec::new();
                let mut errors = Vec::new();
                let mut metadata = None;
                for path in filtered {
                    match FileEntry::from_path(path, tool, &worker_ctx, &mut thumbnail_budget) {
                        Ok((entry, info)) => {
                            files.push(entry);
                            if !tool.is_multi_file() {
                                metadata = info;
                                break;
                            }
                        }
                        Err(error) => errors.push(error),
                    }
                }
                WorkerResult::SourcesLoaded {
                    tool,
                    files,
                    metadata,
                    errors,
                }
            },
        );
    }

    fn finish_loading_sources(
        &mut self,
        tool: Tool,
        mut files: Vec<FileEntry>,
        metadata: Option<PdfInfo>,
        errors: Vec<String>,
    ) {
        self.status = if errors.is_empty() {
            JobStatus::Idle
        } else {
            JobStatus::Error(errors.join("\n"))
        };
        if files.is_empty() {
            return;
        }
        if tool.is_multi_file() {
            self.files.append(&mut files);
            return;
        }

        let count = files[0].pages.len();
        self.files = files;
        if count > 0 {
            match tool {
                Tool::Split => {
                    let mid = count / 2;
                    self.split_ranges = if count == 1 {
                        "1".into()
                    } else {
                        format!("1-{mid}, {}-end", mid + 1)
                    };
                }
                Tool::ReorderPages => self.reorder_spec = format!("1-{count}"),
                Tool::ExtractPages => {
                    self.extract_spec = if count == 1 { "1".into() } else { "1-2".into() }
                }
                Tool::RemovePages => self.remove_spec = "1".into(),
                _ => {}
            }
        }
        if tool == Tool::InfoMetadata {
            self.meta_edit = metadata
                .as_ref()
                .map_or_else(PdfMetadata::default, |info| info.metadata.clone());
            self.info_loaded = metadata;
        }
    }

    fn pick_files(&mut self, ctx: &egui::Context) {
        let Some(tool) = self.active_tool else {
            return;
        };
        let dialog = if tool.accepts_images() {
            rfd::FileDialog::new()
                .set_title("Pilih File Gambar")
                .add_filter("Gambar", &["jpg", "jpeg", "png", "bmp", "webp"])
        } else {
            rfd::FileDialog::new()
                .set_title("Pilih File PDF")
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
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                .unwrap_or_else(|_| WorkerResult::Error("Gagal memproses file.".into()));
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    fn poll_worker(&mut self) {
        let Some(receiver) = &self.worker_rx else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                WorkerResult::Error("Proses latar belakang berhenti.".into())
            }
        };
        self.worker_rx = None;
        match result {
            WorkerResult::SourcesLoaded {
                tool,
                files,
                metadata,
                errors,
            } => {
                self.finish_loading_sources(tool, files, metadata, errors);
            }
            WorkerResult::Success {
                message,
                open_target,
                is_dir,
            } => {
                self.status = JobStatus::Success {
                    message,
                    open_target,
                    is_dir,
                };
                self.refresh_output_files();
            }
            WorkerResult::Error(error) => self.status = JobStatus::Error(error),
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
                self.spawn_job(
                    "Menggabungkan PDF...",
                    ctx,
                    move || match pdf_ops::merge_pdfs(&inputs, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    },
                );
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
                self.spawn_job(
                    "Menghapus halaman...",
                    ctx,
                    move || match pdf_ops::remove_pages(&input, &spec, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    },
                );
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
                self.spawn_job(
                    "Mengompres PDF...",
                    ctx,
                    move || match pdf_ops::compress_pdf(&input, &out) {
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
                    },
                );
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
                self.spawn_job(
                    "Menambahkan watermark...",
                    ctx,
                    move || match pdf_ops::add_watermark(&input, &opts, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    },
                );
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
                self.spawn_job(
                    "Membuka password PDF...",
                    ctx,
                    move || match pdf_ops::unlock_pdf(&input, &pass, &out) {
                        Ok(message) => WorkerResult::Success {
                            message,
                            open_target: out,
                            is_dir: false,
                        },
                        Err(e) => WorkerResult::Error(e),
                    },
                );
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
        self.spawn_job(
            "Membalik urutan halaman...",
            ctx,
            move || match pdf_ops::reverse_pages(&input, &out) {
                Ok(message) => WorkerResult::Success {
                    message,
                    open_target: out,
                    is_dir: false,
                },
                Err(e) => WorkerResult::Error(e),
            },
        );
    }
}

impl eframe::App for VitoPdfApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        if let Some(editor) = &mut self.editor {
            match editor.show(ctx, &self.output_dir, self.dark_mode) {
                Some(crate::editor::EditorAction::Home) => {
                    self.editor = None;
                    self.refresh_output_files();
                }
                Some(crate::editor::EditorAction::OutputSettings) => self.output_settings = true,
                None => {}
            }
            self.render_output_settings(ctx);
            return;
        }
        self.handle_dropped_files(ctx);

        let p = self.palette();
        let is_running = matches!(self.status, JobStatus::Running(_));

        let content_id = if self.show_output_folder {
            "output"
        } else {
            self.active_tool.map_or("home", |tool| tool.title())
        };

        egui::TopBottomPanel::top("top_bar")
            .show_separator_line(true)
            .frame(egui::Frame::new().fill(p.surface_container_lowest))
            .show(ctx, |ui| {
                page_layout(ui, 10, |ui| {
                    ui.horizontal(|ui| {
                        let show_label = ui.available_width() >= 540.0;
                        if self.show_output_folder || self.active_tool.is_some() {
                            if ui
                                .add_enabled(
                                    !is_running || self.show_output_folder,
                                    egui::Button::new("‹ Kembali"),
                                )
                                .clicked()
                            {
                                if self.show_output_folder {
                                    self.show_output_folder = false;
                                    self.confirm_clear_all = false;
                                } else {
                                    self.go_home();
                                }
                            }
                        } else {
                            let (mark, _) =
                                ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::hover());
                            ui.painter().rect_filled(mark, 7, p.primary_btn);
                            draw_doc_icon(ui.painter(), mark.shrink(1.0), Color32::WHITE);
                            ui.label(rt_bold("VitoPDF", 21.0, p.on_surface));
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme_toggle_button(ui, self.dark_mode, &p, show_label) {
                                self.dark_mode = !self.dark_mode;
                                self.apply_theme(ctx);
                            }
                            if !self.show_output_folder
                                && ui
                                    .add_enabled(
                                        !is_running,
                                        egui::Button::new(format!(
                                            "Hasil ({})",
                                            self.output_files.len()
                                        )),
                                    )
                                    .on_hover_text("Lihat folder hasil")
                                    .clicked()
                            {
                                self.open_output_folder_view();
                            }
                        });
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.surface))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(content_id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        page_layout(ui, 24, |ui| {
                            if self.show_output_folder {
                                self.render_output_folder_view(ui);
                            } else if let Some(tool) = self.active_tool {
                                self.render_tool_workspace(ui, ctx, tool);
                            } else {
                                self.render_home_grid(ui);
                            }
                        });
                    });
            });

        if let Some(reader) = &mut self.reader
            && !reader.show(ctx)
        {
            self.reader = None;
        }

        self.render_output_settings(ctx);
        let is_hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if is_hovering_files && self.active_tool.is_some() && !self.show_output_folder {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(
                screen,
                0.0,
                Color32::from_rgba_unmultiplied(201, 36, 32, 36),
            );
            let badge_rect = Rect::from_center_size(
                screen.center(),
                Vec2::new((screen.width() - 32.0).min(320.0), 68.0),
            );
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
                "Lepaskan file di sini",
                font_bold(17.0),
                p.primary,
            );
        }
    }
}

impl VitoPdfApp {
    fn render_home_grid(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let width = ui.available_width();

        egui::Frame::new()
            .fill(Color32::from_rgb(45, 29, 32))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(egui::Margin::same(if width >= 600.0 { 28 } else { 18 }))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let intro = |ui: &mut egui::Ui| {
                    ui.label(rt_bold(
                        "Studio PDF\nuntuk kerja offline",
                        if width >= 600.0 {
                            39.0
                        } else if width >= 370.0 {
                            30.0
                        } else {
                            26.0
                        },
                        Color32::from_rgb(255, 245, 234),
                    ));
                    ui.add_space(5.0);
                    ui.label(rt_body(
                        "Olah dokumen di perangkat Anda. Hasil disimpan terpisah dari file asli.",
                        14.0,
                        Color32::from_rgb(231, 204, 198),
                    ));
                };

                if width >= 640.0 {
                    let text_width = ui.available_width() - 228.0;
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(text_width, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            intro,
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            draw_document_stack,
                        );
                    });
                } else {
                    intro(ui);
                }
            });

        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            let edit = egui::Button::new(rt_bold("Edit PDF", 14.0, p.on_primary_btn))
                .fill(p.primary_btn)
                .min_size(Vec2::new(124.0, 38.0));
            if ui.add(edit).clicked() {
                self.editor = Some(crate::editor::Editor::new(ui.ctx(), None));
            }
            ui.label(rt_body(
                "Edit teks, halaman, komentar, dan formulir.",
                13.0,
                p.on_surface_variant,
            ));
        });

        ui.add_space(22.0);
        ui.label(rt_bold("Alat PDF", 21.0, p.on_surface));
        ui.add_space(4.0);

        let cols = if width >= 950.0 {
            4
        } else if width >= 710.0 {
            3
        } else if width >= 480.0 {
            2
        } else {
            1
        };
        let gap = 10.0;
        let card_width = (width - gap * (cols - 1) as f32) / cols as f32;
        let mut chosen = None;
        egui::Grid::new("tools_grid")
            .spacing(Vec2::splat(gap))
            .show(ui, |ui| {
                for (idx, tool) in Tool::ALL.into_iter().enumerate() {
                    let text_width = card_width - 74.0;
                    let title = ui.painter().layout(
                        tool.title().into(),
                        font_bold(15.5),
                        p.on_surface,
                        text_width,
                    );
                    let description = ui.painter().layout(
                        tool.description().into(),
                        FontId::proportional(13.0),
                        p.on_surface_variant,
                        text_width,
                    );
                    let height = (title.size().y + description.size().y + 30.0).max(92.0);
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(card_width, height), egui::Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tool.title())
                    });
                    let accent = tool.display_accent(self.dark_mode);
                    let highlighted = response.hovered() || response.has_focus();
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(10),
                        if highlighted {
                            p.surface_container
                        } else {
                            p.surface_container_lowest
                        },
                        Stroke::new(
                            1.0_f32,
                            if highlighted {
                                accent
                            } else {
                                p.outline_variant
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );

                    let icon = Rect::from_min_size(rect.min + Vec2::splat(14.0), Vec2::splat(38.0));
                    ui.painter()
                        .rect_filled(icon, 8, accent.gamma_multiply(0.14));
                    draw_tool_icon(ui.painter(), icon, tool, accent);
                    let text = rect.min + Vec2::new(62.0, 13.0);
                    let desc_pos = text + Vec2::new(0.0, title.size().y + 4.0);
                    ui.painter().galley(text, title, p.on_surface);
                    ui.painter()
                        .galley(desc_pos, description, p.on_surface_variant);

                    if response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        chosen = Some(tool);
                    }
                    if (idx + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        if let Some(tool) = chosen {
            self.select_tool(tool);
        }
    }

    fn render_tool_workspace(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        let p = self.palette();
        let width = ui.available_width();
        let is_running = matches!(self.status, JobStatus::Running(_));

        ui.label(rt_bold(tool.title(), 28.0, p.on_surface));
        ui.label(rt_body(tool.description(), 14.0, p.on_surface_variant));
        ui.add_space(10.0);

        if width >= 810.0 {
            ui.columns(2, |columns| {
                self.render_left_controls(&mut columns[0], ctx, tool, is_running);
                self.render_live_preview_panel(&mut columns[1], tool, is_running);
            });
        } else {
            self.render_left_controls(ui, ctx, tool, is_running);
            ui.add_space(10.0);
            self.render_live_preview_panel(ui, tool, is_running);
        }
    }

    fn render_left_controls(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        tool: Tool,
        is_running: bool,
    ) {
        let dark = self.dark_mode;
        let p = self.palette();

        // 1. Drag & Drop Upload + File List Card
        card_frame(dark, ui, |ui| {
            ui.label(rt_bold("File sumber", 16.0, p.on_surface));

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
                                "Seret file ke jendela ini · Maks. {} per file",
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
                    Color32::from_rgba_unmultiplied(
                        p.primary.r(),
                        p.primary.g(),
                        p.primary.b(),
                        160,
                    )
                } else {
                    p.outline_variant
                },
                1.5,
                6.0,
                4.0,
            );

            if !self.files.is_empty() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(rt_semibold(
                        format!("{} file dipilih", self.files.len()),
                        12.0,
                        p.on_surface_variant,
                    ));
                    if ui
                        .add_enabled(!is_running, egui::Button::new("Bersihkan").frame(false))
                        .clicked()
                    {
                        self.files.clear();
                        self.info_loaded = None;
                        self.status = JobStatus::Idle;
                    }
                });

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
                                let (dot_rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                                ui.painter()
                                    .circle_filled(dot_rect.center(), 4.5, dot_color);
                                let actions_w = if tool.is_multi_file() { 100.0 } else { 36.0 };
                                let info_w = ui.available_width() - actions_w;
                                ui.vertical(|ui| {
                                    ui.set_width(info_w);
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    let name = entry.file_name();
                                    ui.add(
                                        egui::Label::new(rt_semibold(&name, 13.0, p.on_surface))
                                            .truncate(),
                                    )
                                    .on_hover_text(name);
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
                                        ui.spacing_mut().button_padding.x = 4.0;
                                        let rm_btn = egui::Button::new(
                                            RichText::new("×")
                                                .size(13.0)
                                                .color(p.on_surface_variant),
                                        )
                                        .fill(p.surface_container_lowest)
                                        .stroke(Stroke::new(1.0_f32, p.outline_variant))
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::splat(26.0));
                                        if ui
                                            .add_enabled(!is_running, rm_btn)
                                            .on_hover_text("Keluarkan file")
                                            .clicked()
                                        {
                                            remove_idx = Some(idx);
                                        }
                                        if tool.is_multi_file() {
                                            if file_move_button(
                                                ui,
                                                !is_running && idx + 1 < len,
                                                false,
                                                &p,
                                            ) {
                                                move_down = Some(idx);
                                            }
                                            if file_move_button(
                                                ui,
                                                !is_running && idx > 0,
                                                true,
                                                &p,
                                            ) {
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

        if !matches!(tool, Tool::Merge | Tool::Compress) {
            ui.add_space(8.0);
            self.render_tool_options(ui, tool, is_running);
        }

        ui.add_space(8.0);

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

        let required_files = if tool == Tool::Merge { 2 } else { 1 };
        let can_run = !is_running && self.files.len() >= required_files;
        if tool == Tool::Merge && self.files.len() < required_files {
            ui.label(rt_body(
                "Pilih minimal dua PDF untuk digabungkan.",
                12.0,
                p.on_surface_variant,
            ));
        }
        ui.vertical_centered(|ui| {
            let action = egui::Button::new(rt_bold(action_text, 14.0, p.on_primary_btn))
                .fill(p.primary_btn)
                .min_size(Vec2::new(ui.available_width(), 42.0))
                .wrap();
            if ui.add_enabled(can_run, action).clicked() {
                self.execute_active_tool(ctx.clone());
            }

            if tool == Tool::ReorderPages {
                let reverse = egui::Button::new("Balik Semua Halaman")
                    .min_size(Vec2::new(ui.available_width(), 36.0))
                    .wrap();
                if ui.add_enabled(can_run, reverse).clicked() {
                    self.execute_reverse_pages(ctx.clone());
                }
            }
        });

        ui.add_space(14.0);

        // 4. Status Banner
        self.render_status_banner(ui);
    }

    fn render_live_preview_panel(&mut self, ui: &mut egui::Ui, tool: Tool, is_running: bool) {
        let dark = self.dark_mode;
        let p = self.palette();
        card_frame(dark, ui, |ui| {
            let total_bytes: u64 = self.files.iter().map(|f| f.size_bytes).sum();
            ui.label(rt_bold("Pratinjau", 16.0, p.on_surface));

            if self.files.is_empty() {
                ui.add_space(12.0);
                ui.label(rt_body(
                    "Tambahkan file untuk melihat susunan halaman atau perubahan yang akan diterapkan.",
                    13.0,
                    p.on_surface_variant,
                ));
                ui.add_space(12.0);
                return;
            }

            ui.label(rt_body(
                format!("Total ukuran sumber {}", pdf_ops::format_bytes(total_bytes)),
                12.0,
                p.on_surface_variant,
            ));
            if !matches!(
                tool,
                Tool::ImagesToPdf | Tool::PageNumbers | Tool::Watermark | Tool::Unlock
            ) {
                ui.label(rt_body(
                    "Thumbnail memperlihatkan halaman sumber. Buka pembaca untuk melihat halaman lain.",
                    12.0,
                    p.on_surface_variant,
                ));
            }
            if !tool.accepts_images() {
                ui.menu_button("Buka pembaca PDF", |ui| {
                    for entry in &self.files {
                        if !entry.pages.is_empty() && ui.button(entry.file_name()).clicked() {
                            self.reader = Some(crate::reader::Reader::open(
                                ui.ctx(),
                                entry.path.clone(),
                                entry.pages.len(),
                            ));
                            ui.close_menu();
                        }
                    }
                });
            }
            if !tool.accepts_images() && !is_running {
                let mut selected = None;
                ui.menu_button("Alat dokumen", |ui| {
                    for entry in self.files.iter().filter(|entry| !entry.pages.is_empty()) {
                        ui.menu_button(entry.file_name(), |ui| {
                            if ui.button("Buat PDF yang bisa dicari (OCR)").clicked() {
                                selected = Some((entry.path.clone(), true));
                                ui.close_menu();
                            }
                            if ui.button("Jalankan skrip PDF…").clicked() {
                                selected = Some((entry.path.clone(), false));
                                ui.close_menu();
                            }
                        });
                    }
                });
                if let Some((source, ocr)) = selected {
                    let script = if ocr {
                        None
                    } else {
                        rfd::FileDialog::new()
                            .set_title("Pilih skrip PDF")
                            .add_filter("JSON", &["json"])
                            .pick_file()
                    };
                    if ocr || script.is_some() {
                        let stem = source
                            .file_stem()
                            .and_then(|name| name.to_str())
                            .unwrap_or("dokumen");
                        let output = pdf_ops::build_unique_output_path(
                            &self.output_dir,
                            stem,
                            if ocr { "ocr" } else { "edited" },
                        );
                        self.spawn_job("Memproses dokumen…", ui.ctx().clone(), move || {
                            let result = match script {
                                Some(path) => pdf_ops::read_input(&path)
                                    .and_then(|bytes| {
                                        serde_json::from_slice(&bytes).map_err(|e| e.to_string())
                                    })
                                    .and_then(|recipe| {
                                        crate::workbench::run(&source, &output, recipe)
                                    }),
                                None => crate::workbench::ocr(&source, &output),
                            };
                            match result {
                                Ok(_) => WorkerResult::Success {
                                    message: format!("PDF tersimpan di {}", output.display()),
                                    open_target: output,
                                    is_dir: false,
                                },
                                Err(error) => WorkerResult::Error(error),
                            }
                        });
                    }
                }
            }
            ui.separator();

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

        ui.label(
            RichText::new(format!(
                "Urutan gabungan · {} file · {} halaman",
                self.files.len(),
                total_pages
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
                        &format!("F{} • Hal {}", file_idx + 1, page.info.page_num),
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
                            ui.horizontal_wrapped(|ui| {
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
                        RichText::new(format!(
                            "... dan {} file pecahan lainnya.",
                            groups.len() - 12
                        ))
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
                let marked = to_remove.contains(&page.info.page_num);
                let clicked = draw_page_thumb_card(
                    ui,
                    self.dark_mode,
                    page,
                    0,
                    &format!("Hal {}", page.info.page_num),
                    if marked { "HAPUS" } else { "SIMPAN" },
                    None,
                    if marked { BRAND_RED } else { SAFE_GREEN },
                    marked,
                    !is_running,
                );
                if clicked {
                    toggled = Some(page.info.page_num);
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
                let is_sel = selected.contains(&page.info.page_num);
                let clicked = draw_page_thumb_card(
                    ui,
                    self.dark_mode,
                    page,
                    0,
                    &format!("Hal {}", page.info.page_num),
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
                    toggled = Some(page.info.page_num);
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

        ui.horizontal_wrapped(|ui| {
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
                    RichText::new(format!("Pratinjau urutan akhir ({} halaman):", order.len()))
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
                let will_rot = target_set.contains(&page.info.page_num);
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
                    &format!("Hal {}", page.info.page_num),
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
                    &format!("Hal {}", page.info.page_num),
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
                        Position::TopLeft => (
                            Pos2::new(rect.left() + m_px, rect.top() + m_px),
                            egui::Align2::LEFT_TOP,
                        ),
                        Position::TopCenter => (
                            Pos2::new(rect.center().x, rect.top() + m_px),
                            egui::Align2::CENTER_TOP,
                        ),
                        Position::TopRight => (
                            Pos2::new(rect.right() - m_px, rect.top() + m_px),
                            egui::Align2::RIGHT_TOP,
                        ),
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
                    if s.trim().is_empty() { "-" } else { s.trim() }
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
                ui.label(format!(
                    "Pembuat: {}",
                    show_or_dash(&self.meta_edit.creator)
                ));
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
                        &format!("Hal {}", page.info.page_num),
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
            Tool::Merge | Tool::Compress => {}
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
                                ui.label("Rentang");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.split_ranges)
                                        .desired_width(f32::INFINITY),
                                );
                                ui.add_space(4.0);
                                ui.label(rt_body(
                                    "Contoh: 1-2, 3-5, 6-end",
                                    11.5,
                                    p.on_surface_variant,
                                ));
                            }
                            SplitModeChoice::EveryN => {
                                ui.horizontal_wrapped(|ui| {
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
                        ui.label("Nomor");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.remove_spec)
                                .desired_width(f32::INFINITY),
                        );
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
                        ui.label("Nomor");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.extract_spec)
                                .desired_width(f32::INFINITY),
                        );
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
                        ui.label("Urutan");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.reorder_spec)
                                .desired_width(f32::INFINITY),
                        );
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
                        ui.label("Halaman (kosong = semua)");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.rotate_pages)
                                .desired_width(f32::INFINITY),
                        );
                    });
                });
            }
            Tool::PageNumbers => {
                card_frame(dark, ui, |ui| {
                    ui.label(rt_bold("Pengaturan Nomor Halaman", 15.0, p.on_surface));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!is_running, |ui| {
                        let field_width = ui.available_width() - 110.0;
                        ui.spacing_mut().slider_width = (field_width - 52.0).min(145.0);
                        egui::Grid::new("pagenum_grid")
                            .num_columns(2)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Posisi:");
                                egui::ComboBox::from_id_salt("pn_pos")
                                    .width(field_width.min(162.0))
                                    .truncate()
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
                                    .width(field_width.min(162.0))
                                    .truncate()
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
                                ui.add(egui::Slider::new(
                                    &mut self.page_num_opts.font_size,
                                    7.0..=36.0,
                                ));
                                ui.end_row();

                                ui.label("Margin Tepi:");
                                ui.add(egui::Slider::new(
                                    &mut self.page_num_opts.margin,
                                    8.0..=72.0,
                                ));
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
                        let field_width = ui.available_width() - 110.0;
                        ui.spacing_mut().slider_width = (field_width - 52.0).min(145.0);
                        egui::Grid::new("wm_grid")
                            .num_columns(2)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Teks:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.watermark_opts.text)
                                        .desired_width(field_width),
                                );
                                ui.end_row();

                                ui.label("Posisi:");
                                egui::ComboBox::from_id_salt("wm_place")
                                    .width(field_width.min(162.0))
                                    .truncate()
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
                                ui.add(egui::Slider::new(
                                    &mut self.watermark_opts.font_size,
                                    12.0..=120.0,
                                ));
                                ui.end_row();

                                ui.label("Opasitas:");
                                ui.add(egui::Slider::new(
                                    &mut self.watermark_opts.opacity,
                                    0.05..=1.0,
                                ));
                                ui.end_row();

                                if self.watermark_opts.placement
                                    == WatermarkPlacement::CenterDiagonal
                                {
                                    ui.label("Sudut (°):");
                                    ui.add(egui::Slider::new(
                                        &mut self.watermark_opts.angle_deg,
                                        -90.0..=90.0,
                                    ));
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
                        let field_width = ui.available_width() - 110.0;
                        ui.spacing_mut().slider_width = (field_width - 52.0).min(145.0);
                        egui::Grid::new("img_grid")
                            .num_columns(2)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Ukuran:");
                                egui::ComboBox::from_id_salt("img_size")
                                    .width(field_width.min(162.0))
                                    .truncate()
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
                        ui.label("Kata sandi");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.unlock_password)
                                .password(true)
                                .desired_width(f32::INFINITY),
                        );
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
                        let field_width = ui.available_width() - 110.0;
                        egui::Grid::new("meta_edit_grid")
                            .num_columns(2)
                            .spacing(Vec2::new(12.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Judul:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.meta_edit.title)
                                        .desired_width(field_width),
                                );
                                ui.end_row();
                                ui.label("Penulis:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.meta_edit.author)
                                        .desired_width(field_width),
                                );
                                ui.end_row();
                                ui.label("Subjek:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.meta_edit.subject)
                                        .desired_width(field_width),
                                );
                                ui.end_row();
                                ui.label("Kata Kunci:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.meta_edit.keywords)
                                        .desired_width(field_width),
                                );
                                ui.end_row();
                                ui.label("Pembuat:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.meta_edit.creator)
                                        .desired_width(field_width),
                                );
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
        let managed = self.is_managed_output();
        let count = self.output_files.len();
        let total_bytes = self.output_files.iter().map(|file| file.size_bytes).sum();

        ui.label(rt_bold("Folder hasil", 28.0, p.on_surface));
        ui.label(rt_body(
            format!(
                "{count} PDF · {} · {}",
                pdf_ops::format_bytes(total_bytes),
                self.output_dir.display()
            ),
            13.0,
            p.on_surface_variant,
        ));
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            if ui.button("Atur folder…").clicked() {
                self.output_settings = true;
            }
            if ui.button("Buka folder").clicked() {
                match std::fs::create_dir_all(&self.output_dir) {
                    Ok(()) => open_in_os(&self.output_dir),
                    Err(error) => {
                        self.output_folder_msg = Some(format!("Gagal membuka folder: {error}"))
                    }
                }
            }
            if ui.button("Muat ulang").clicked() {
                self.refresh_output_files();
                self.output_folder_msg = None;
                self.confirm_clear_all = false;
            }
            if ui
                .add_enabled(
                    managed && count > 0 && !self.confirm_clear_all,
                    egui::Button::new("Hapus semua"),
                )
                .clicked()
            {
                self.confirm_clear_all = true;
            }
        });

        if self.confirm_clear_all {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(p.error_container)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(rt_semibold(
                        "Hapus permanen semua PDF di folder hasil?",
                        13.5,
                        p.on_error_container,
                    ));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Batal").clicked() {
                            self.confirm_clear_all = false;
                        }
                        if ui
                            .add(
                                egui::Button::new(rt_semibold(
                                    "Ya, hapus semua",
                                    13.0,
                                    p.on_primary_btn,
                                ))
                                .fill(p.primary_btn),
                            )
                            .clicked()
                        {
                            self.output_folder_msg =
                                Some(match pdf_ops::clear_output_dir(&self.output_dir) {
                                    Ok(n) => format!("{n} file dihapus."),
                                    Err(error) => error,
                                });
                            self.refresh_output_files();
                            self.confirm_clear_all = false;
                        }
                    });
                });
        }
        if let Some(message) = &self.output_folder_msg {
            ui.label(rt_body(message, 13.0, p.on_surface));
        }
        ui.add_space(8.0);

        card_frame(dark, ui, |ui| {
            if self.output_files.is_empty() {
                ui.label(rt_bold("Belum ada file hasil", 16.0, p.on_surface));
                ui.label(rt_body(
                    "PDF yang sudah diproses akan muncul di sini.",
                    13.0,
                    p.on_surface_variant,
                ));
                return;
            }

            let mut delete = None;
            for (index, file) in self.output_files.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }

                let actions = |ui: &mut egui::Ui, delete: &mut Option<PathBuf>| {
                    if ui.button("Buka").clicked() {
                        open_in_os(&file.path);
                    }
                    if managed
                        && ui
                            .add(
                                egui::Button::new(rt_semibold("Hapus", 13.0, p.on_error_container))
                                    .fill(p.error_container),
                            )
                            .clicked()
                    {
                        *delete = Some(file.path.clone());
                    }
                };
                let details = |ui: &mut egui::Ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add(
                        egui::Label::new(rt_semibold(&file.name, 14.0, p.on_surface)).truncate(),
                    )
                    .on_hover_text(&file.name);
                    ui.label(rt_body(
                        format!(
                            "{} · {}",
                            pdf_ops::format_bytes(file.size_bytes),
                            format_relative_time(file.modified)
                        ),
                        12.0,
                        p.on_surface_variant,
                    ));
                };

                if ui.available_width() >= 500.0 {
                    ui.horizontal(|ui| {
                        let details_w = ui.available_width() - 144.0;
                        ui.vertical(|ui| {
                            ui.set_width(details_w);
                            details(ui);
                        });
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            actions(ui, &mut delete);
                        });
                    });
                } else {
                    details(ui);
                    ui.horizontal_wrapped(|ui| actions(ui, &mut delete));
                }
            }

            if let Some(path) = delete {
                self.output_folder_msg = Some(
                    match pdf_ops::delete_output_file_in_dir(&self.output_dir, &path) {
                        Ok(()) => {
                            self.refresh_output_files();
                            "File dihapus.".to_owned()
                        }
                        Err(error) => error,
                    },
                );
            }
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

/// Shows page order, extracted text and the operation applied to each page.
#[allow(clippy::too_many_arguments)]
fn draw_page_thumb_card(
    ui: &mut egui::Ui,
    dark_mode: bool,
    page: &PageCard,
    extra_rotation: i64,
    top_label: &str,
    status_badge: &str,
    footer_note: Option<&str>,
    accent: Color32,
    dimmed: bool,
    clickable: bool,
) -> bool {
    let p = ThemePalette::from_dark(dark_mode);
    let total_rot = (page.info.rotation + extra_rotation).rem_euclid(360);
    let (eff_w, eff_h) = if total_rot == 90 || total_rot == 270 {
        (page.info.height_pt, page.info.width_pt)
    } else {
        (page.info.width_pt, page.info.height_pt)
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
    let badge_galley =
        ui.painter()
            .layout_no_wrap(status_badge.to_string(), FontId::monospace(9.0), badge_fg);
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

    if let Some(texture) = &page.texture {
        let angle = (extra_rotation.rem_euclid(360) as f32).to_radians();
        let swap_axes = extra_rotation.rem_euclid(180) == 90;
        let size = texture.size_vec2();
        let projected = if swap_axes {
            Vec2::new(size.y, size.x)
        } else {
            size
        };
        let inset = paper_rect.shrink(3.0);
        let scale = (inset.width() / projected.x).min(inset.height() / projected.y);
        let image = egui::Image::new((texture.id(), size * scale))
            .rotate(angle, Vec2::splat(0.5))
            .tint(if dimmed {
                Color32::from_white_alpha(105)
            } else {
                Color32::WHITE
            });
        image.paint_at(ui, Rect::from_center_size(inset.center(), size * scale));
    } else if !page.info.snippet.is_empty() {
        let body_rect = paper_rect.shrink(7.0);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
        child.set_clip_rect(body_rect);
        child.label(rt_body(&page.info.snippet, 9.5, p.on_surface_variant));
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

fn file_move_button(ui: &mut egui::Ui, enabled: bool, up: bool, p: &ThemePalette) -> bool {
    let label = if up {
        "Pindah ke atas"
    } else {
        "Pindah ke bawah"
    };
    let response = ui.add_enabled(
        enabled,
        egui::Button::new("")
            .fill(p.surface_container_lowest)
            .min_size(Vec2::splat(26.0)),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let painter = ui.painter();
    let direction = if up { -1.0 } else { 1.0 };
    let center = response.rect.center();
    let tip = center + Vec2::new(0.0, 4.0 * direction);
    let shoulder = center + Vec2::new(0.0, 0.5 * direction);
    let stroke = Stroke::new(1.3_f32, if enabled { p.on_surface } else { p.outline });
    painter.line_segment([center - Vec2::new(0.0, 4.0 * direction), tip], stroke);
    painter.line_segment([shoulder - Vec2::new(3.5, 0.0), tip], stroke);
    painter.line_segment([shoulder + Vec2::new(3.5, 0.0), tip], stroke);
    response.on_hover_text(label).clicked()
}

fn page_layout(ui: &mut egui::Ui, vertical_padding: i8, contents: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width();
    let gutter = if width < 540.0 { 12.0 } else { 28.0 };
    let content_width = (width - 2.0 * gutter).min(1160.0);
    let padding = (width - content_width) / 2.0;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(0, vertical_padding))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(padding);
                ui.vertical(|ui| {
                    ui.set_width(content_width);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    contents(ui);
                });
            });
        });
}

fn draw_document_stack(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(196.0, 132.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let coral = Color32::from_rgb(235, 130, 117);
    let paper = Color32::from_rgb(255, 239, 224);

    for (offset, angle, fill) in [
        (Vec2::new(-24.0, 0.0), -0.29, Color32::from_rgb(126, 74, 73)),
        (Vec2::new(23.0, -3.0), 0.26, coral),
    ] {
        let rotation = egui::emath::Rot2::from_angle(angle);
        let corners = [
            Vec2::new(-36.0, -49.0),
            Vec2::new(36.0, -49.0),
            Vec2::new(36.0, 49.0),
            Vec2::new(-36.0, 49.0),
        ];
        painter.add(egui::Shape::convex_polygon(
            corners
                .into_iter()
                .map(|point| center + offset + rotation * point)
                .collect(),
            fill,
            Stroke::NONE,
        ));
    }

    let front = Rect::from_center_size(center, Vec2::new(77.0, 108.0));
    painter.rect_filled(
        front.translate(Vec2::new(0.0, 4.0)),
        4,
        Color32::from_black_alpha(40),
    );
    painter.rect_filled(front, 4, paper);
    painter.text(
        front.left_top() + Vec2::new(12.0, 18.0),
        egui::Align2::LEFT_TOP,
        "PDF",
        font_bold(22.0),
        Color32::from_rgb(126, 56, 52),
    );
    for (y, length) in [(57.0, 52.0), (69.0, 45.0), (81.0, 33.0)] {
        let start = front.left_top() + Vec2::new(12.0, y);
        painter.line_segment(
            [start, start + Vec2::new(length, 0.0)],
            Stroke::new(2.0_f32, Color32::from_rgb(190, 143, 131)),
        );
    }
}

fn pill_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| ui.label(rt_semibold(text, 11.5, fg)));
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
    let border = if hovered {
        p.outline
    } else {
        p.outline_variant
    };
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
            ui.painter()
                .line_segment([p1, p2], Stroke::new(1.3_f32, fg));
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

    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Mode {label}"))
    });
    resp.on_hover_text(format!("Mode {label}"))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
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
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui);
        });
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let fonts_dir = if cfg!(windows) {
        PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()))
            .join("Fonts")
    } else {
        PathBuf::from("/usr/share/fonts/truetype/dejavu")
    };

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

    let has_reg = cfg!(windows) && try_load("ui_regular", "segoeui.ttf");
    let has_semi = cfg!(windows) && try_load("ui_semibold", "seguisb.ttf");
    let has_bold = try_load(
        "ui_bold",
        if cfg!(windows) {
            "segoeuib.ttf"
        } else {
            "DejaVuSans-Bold.ttf"
        },
    );
    let has_mono = cfg!(windows) && try_load("mono_regular", "consola.ttf");
    let has_sym = cfg!(windows) && try_load("ui_symbol", "seguisym.ttf");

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

    ctx.set_fonts(fonts);
}

fn font_bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}

fn font_semibold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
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
