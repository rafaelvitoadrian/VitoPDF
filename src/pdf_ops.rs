use flate2::Compression;
use flate2::write::ZlibEncoder;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::collections::HashSet;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Batas masukan untuk parser yang membaca seluruh file ke memori.
pub const MAX_FILE_SIZE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct OutputFileItem {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
    pub modified: SystemTime,
}

/// Mengembalikan folder penyimpanan tunggal (`vitopdf_output`) di sebelah file `.exe`.
pub fn default_output_dir() -> PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("vitopdf_output");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Membuat path file unik di dalam `output_dir` agar tidak menimpa hasil sebelumnya.
pub fn build_unique_output_path(output_dir: &Path, stem: &str, suffix: &str) -> PathBuf {
    let _ = std::fs::create_dir_all(output_dir);
    let clean_stem: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean_stem = if clean_stem.is_empty() {
        "dokumen".to_string()
    } else {
        clean_stem
    };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut candidate = output_dir.join(format!("{clean_stem}_{suffix}_{ts}.pdf"));
    let mut counter = 2u32;
    while candidate.exists() {
        candidate = output_dir.join(format!("{clean_stem}_{suffix}_{ts}_{counter}.pdf"));
        counter += 1;
    }
    candidate
}

/// Periksa ukuran sumber sebelum memuat isi file.
pub fn validate_input_file_size(path: &Path) -> Result<u64, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|e| format!("Gagal membaca file '{}': {e}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!("'{}' bukan file biasa.", path.display()));
    }
    let size = metadata.len();
    if size > MAX_FILE_SIZE_BYTES {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("file");
        return Err(format!(
            "File '{name}' ({}) melebihi batas maksimal {}.",
            format_bytes(size),
            format_bytes(MAX_FILE_SIZE_BYTES)
        ));
    }
    Ok(size)
}

/// Baca paling banyak satu byte di atas batas agar perubahan ukuran setelah pemeriksaan
/// metadata tidak membuat pembacaan berjalan tanpa batas.
pub fn read_input(path: &Path) -> Result<Vec<u8>, String> {
    validate_input_file_size(path)?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_FILE_SIZE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("Gagal membaca '{}': {e}", path.display()))?;
    if bytes.len() as u64 > MAX_FILE_SIZE_BYTES {
        return Err(format!(
            "File melebihi batas {}",
            format_bytes(MAX_FILE_SIZE_BYTES)
        ));
    }
    Ok(bytes)
}

/// Kirim hasil melalui file sementara di direktori tujuan. persist_noclobber
/// mencegah sumber atau hasil proses lain tertimpa.
pub(crate) fn publish_pdf(
    output: &Path,
    save: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<u64, String> {
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder tujuan: {e}"))?;
    let mut temporary = tempfile::Builder::new()
        .suffix(".vito.tmp")
        .tempfile_in(parent)
        .map_err(|e| format!("Gagal membuat file sementara: {e}"))?;
    let file = temporary.as_file_mut();
    save(file).map_err(|e| format!("Gagal menyimpan PDF: {e}"))?;
    let size = file
        .seek(std::io::SeekFrom::Start(0))
        .and_then(|_| file.metadata().map(|m| m.len()))
        .map_err(|e| format!("Gagal memeriksa hasil PDF: {e}"))?;
    let mut header = [0; 5];
    if file.read_exact(&mut header).is_err() || &header != b"%PDF-" {
        return Err("Header PDF hasil tidak valid.".to_owned());
    }
    file.sync_all()
        .map_err(|e| format!("Gagal menyinkronkan hasil PDF: {e}"))?;
    temporary
        .persist_noclobber(output)
        .map_err(|e| format!("Gagal menyimpan ke '{}': {e}", output.display()))?;
    Ok(size)
}

fn save_pdf_checked(doc: &mut Document, output: &Path) -> Result<u64, String> {
    publish_pdf(output, |file| doc.save_to(file))
}

fn open_structured_pdf(path: &Path) -> Result<pdfcraft_cos::Document, String> {
    pdfcraft_cos::Document::open(Arc::new(read_input(path)?))
        .map_err(|e| format!("Gagal membuka '{}': {e}", path.display()))
}

fn save_structured_pdf(doc: &pdfcraft_cos::Document, output: &Path) -> Result<(), String> {
    let bytes = Arc::new(
        pdfcraft_cos::write_full(doc, &pdfcraft_cos::SaveOptions::default())
            .map_err(|e| format!("Gagal menulis PDF: {e}"))?,
    );
    let reopened = pdfcraft_cos::Document::open(Arc::clone(&bytes))
        .map_err(|e| format!("Hasil PDF tidak dapat dibuka ulang: {e}"))?;
    let expected = pdfcraft_organize::page_count(doc).map_err(|e| e.to_string())?;
    let actual = pdfcraft_organize::page_count(&reopened).map_err(|e| e.to_string())?;
    if actual != expected {
        return Err("Jumlah halaman hasil PDF tidak konsisten.".to_owned());
    }
    publish_pdf(output, |file| file.write_all(bytes.as_slice()))?;
    Ok(())
}

/// Membaca daftar semua file di dalam folder output (diurutkan dari yang terbaru).
pub fn list_output_files(output_dir: &Path) -> Vec<OutputFileItem> {
    let Ok(entries) = std::fs::read_dir(output_dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) || !is_pdf_path(&path) {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        if name.ends_with(".vito.tmp") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        items.push(OutputFileItem {
            path,
            name,
            size_bytes: meta.len(),
            modified,
        });
    }
    items.sort_by(|a, b| b.modified.cmp(&a.modified));
    items
}

fn is_pdf_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

/// Menghapus satu file output secara aman (memastikan file berada di dalam `output_dir`).
pub fn delete_output_file_in_dir(output_dir: &Path, path: &Path) -> Result<(), String> {
    let canon_dir =
        std::fs::canonicalize(output_dir).map_err(|e| format!("Folder output tidak valid: {e}"))?;
    let canon_file =
        std::fs::canonicalize(path).map_err(|e| format!("File tidak ditemukan: {e}"))?;
    if canon_file.parent() != Some(canon_dir.as_path()) || !is_pdf_path(&canon_file) {
        return Err(
            "Ditolak demi keamanan: file berada di luar folder output VitoPDF.".to_string(),
        );
    }
    std::fs::remove_file(&canon_file)
        .map_err(|e| format!("Gagal menghapus '{}': {e}", path.display()))
}

/// Menghapus semua file di dalam folder output secara aman.
pub fn clear_output_dir(output_dir: &Path) -> Result<usize, String> {
    let items = list_output_files(output_dir);
    let mut deleted = 0usize;
    for item in items {
        delete_output_file_in_dir(output_dir, &item.path)?;
        deleted += 1;
    }
    Ok(deleted)
}

#[derive(Debug, Clone)]
pub struct PagePreview {
    pub page_num: u32,
    pub width_pt: f32,
    pub height_pt: f32,
    pub rotation: i64,
    pub snippet: String,
}

/// Ambil informasi dan geometri dari satu pembacaan dokumen.
pub fn inspect_pdf(bytes: &[u8]) -> Result<(PdfInfo, Vec<PagePreview>), String> {
    let mut doc = Document::load_mem(bytes).map_err(|e| format!("Gagal membuka PDF: {e}"))?;
    let encrypted = doc.is_encrypted();
    let locked = encrypted && doc.decrypt("").is_err();
    let info = pdf_info(&doc, bytes.len() as u64, encrypted);
    let pages = if locked {
        Vec::new()
    } else {
        page_previews(&mut doc)
    };
    Ok((info, pages))
}

fn page_previews(doc: &mut Document) -> Vec<PagePreview> {
    flatten_inherited_page_attrs(doc);
    let pages = doc.get_pages();
    let mut previews = Vec::with_capacity(pages.len());

    for (page_num, page_id) in pages {
        let (_, _, w, h) = get_page_box(doc, page_id);
        let rotation = doc
            .get_dictionary(page_id)
            .ok()
            .and_then(|d| d.get(b"Rotate").ok())
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0)
            .rem_euclid(360);

        // Ambil cuplikan teks halaman (maks 90 karakter)
        let raw_text = if page_num <= 36 {
            doc.extract_text(&[page_num]).unwrap_or_default()
        } else {
            String::new()
        };
        let cleaned: String = raw_text.split_whitespace().collect::<Vec<_>>().join(" ");
        let snippet = if cleaned.chars().count() > 85 {
            let s: String = cleaned.chars().take(82).collect();
            format!("{s}...")
        } else {
            cleaned
        };

        previews.push(PagePreview {
            page_num,
            width_pt: w,
            height_pt: h,
            rotation,
            snippet,
        });
    }
    previews
}

/// Mengubah daftar nomor halaman terurut menjadi format ringkas, contoh `[1,2,3,5]` -> `"1-3, 5"`.
pub fn format_page_spec(pages: &[u32]) -> String {
    if pages.is_empty() {
        return String::new();
    }
    let mut sorted: Vec<u32> = pages.to_vec();
    sorted.sort_unstable();
    sorted.dedup();

    let mut parts = Vec::new();
    let mut start = sorted[0];
    let mut prev = sorted[0];

    for &p in &sorted[1..] {
        if p == prev + 1 {
            prev = p;
        } else {
            if start == prev {
                parts.push(start.to_string());
            } else {
                parts.push(format!("{start}-{prev}"));
            }
            start = p;
            prev = p;
        }
    }
    if start == prev {
        parts.push(start.to_string());
    } else {
        parts.push(format!("{start}-{prev}"));
    }
    parts.join(", ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitMode {
    ByRanges(String),
    EveryNPages(u32),
    EveryPage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Position {
    pub fn label(&self) -> &'static str {
        match self {
            Position::TopLeft => "Kiri Atas",
            Position::TopCenter => "Tengah Atas",
            Position::TopRight => "Kanan Atas",
            Position::BottomLeft => "Kiri Bawah",
            Position::BottomCenter => "Tengah Bawah",
            Position::BottomRight => "Kanan Bawah",
        }
    }

    pub const ALL: [Position; 6] = [
        Position::BottomCenter,
        Position::BottomRight,
        Position::BottomLeft,
        Position::TopCenter,
        Position::TopRight,
        Position::TopLeft,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageNumberFormat {
    NumberOnly,
    NumberOfTotal,
    HalamanOfTotal,
    PageOfTotal,
}

impl PageNumberFormat {
    pub fn label(&self) -> &'static str {
        match self {
            PageNumberFormat::NumberOnly => "1, 2, 3",
            PageNumberFormat::NumberOfTotal => "1 / 10",
            PageNumberFormat::HalamanOfTotal => "Halaman 1 dari 10",
            PageNumberFormat::PageOfTotal => "Page 1 of 10",
        }
    }

    pub const ALL: [PageNumberFormat; 4] = [
        PageNumberFormat::NumberOnly,
        PageNumberFormat::NumberOfTotal,
        PageNumberFormat::HalamanOfTotal,
        PageNumberFormat::PageOfTotal,
    ];

    pub fn format(&self, current: u32, total: u32) -> String {
        match self {
            PageNumberFormat::NumberOnly => format!("{current}"),
            PageNumberFormat::NumberOfTotal => format!("{current} / {total}"),
            PageNumberFormat::HalamanOfTotal => format!("Halaman {current} dari {total}"),
            PageNumberFormat::PageOfTotal => format!("Page {current} of {total}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PageNumberOptions {
    pub position: Position,
    pub format: PageNumberFormat,
    pub font_size: f32,
    pub margin: f32,
    pub start_number: u32,
    pub skip_first_page: bool,
}

impl Default for PageNumberOptions {
    fn default() -> Self {
        Self {
            position: Position::BottomCenter,
            format: PageNumberFormat::NumberOfTotal,
            font_size: 11.0,
            margin: 24.0,
            start_number: 1,
            skip_first_page: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkPlacement {
    CenterDiagonal,
    CenterHorizontal,
    TopHeader,
    BottomFooter,
}

impl WatermarkPlacement {
    pub fn label(&self) -> &'static str {
        match self {
            WatermarkPlacement::CenterDiagonal => "Tengah Diagonal",
            WatermarkPlacement::CenterHorizontal => "Tengah Mendatar",
            WatermarkPlacement::TopHeader => "Atas (Header)",
            WatermarkPlacement::BottomFooter => "Bawah (Footer)",
        }
    }

    pub const ALL: [WatermarkPlacement; 4] = [
        WatermarkPlacement::CenterDiagonal,
        WatermarkPlacement::CenterHorizontal,
        WatermarkPlacement::TopHeader,
        WatermarkPlacement::BottomFooter,
    ];
}

#[derive(Debug, Clone)]
pub struct WatermarkOptions {
    pub text: String,
    pub font_size: f32,
    pub opacity: f32,
    pub angle_deg: f32,
    pub color: [f32; 3],
    pub placement: WatermarkPlacement,
}

impl Default for WatermarkOptions {
    fn default() -> Self {
        Self {
            text: "RAHASIA".to_string(),
            font_size: 48.0,
            opacity: 0.25,
            angle_deg: 45.0,
            color: [0.6, 0.1, 0.1],
            placement: WatermarkPlacement::CenterDiagonal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagePageSize {
    FitToImage,
    A4Portrait,
    A4Landscape,
    LetterPortrait,
}

impl ImagePageSize {
    pub fn label(&self) -> &'static str {
        match self {
            ImagePageSize::FitToImage => "Sesuai Ukuran Gambar",
            ImagePageSize::A4Portrait => "A4 Portrait",
            ImagePageSize::A4Landscape => "A4 Landscape",
            ImagePageSize::LetterPortrait => "Letter Portrait",
        }
    }

    pub const ALL: [ImagePageSize; 4] = [
        ImagePageSize::A4Portrait,
        ImagePageSize::A4Landscape,
        ImagePageSize::FitToImage,
        ImagePageSize::LetterPortrait,
    ];
}

#[derive(Debug, Clone)]
pub struct CompressReport {
    pub original_bytes: u64,
    pub compressed_bytes: u64,
    pub page_count: usize,
}

impl CompressReport {
    pub fn saved_percent(&self) -> f64 {
        if self.original_bytes == 0 {
            return 0.0;
        }
        let diff = self.original_bytes as f64 - self.compressed_bytes as f64;
        (diff / self.original_bytes as f64) * 100.0
    }
}

#[derive(Debug, Clone, Default)]
pub struct PdfMetadata {
    pub title: String,
    pub author: String,
    pub subject: String,
    pub keywords: String,
    pub creator: String,
}

#[derive(Debug, Clone)]
pub struct PdfInfo {
    pub file_size: u64,
    pub version: String,
    pub page_count: usize,
    pub is_encrypted: bool,
    pub first_page_size_pt: Option<(f32, f32)>,
    pub metadata: PdfMetadata,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Parses a page specification like "1-3, 5, 7-end" preserving order.
pub fn parse_page_spec(spec: &str, max_page: u32) -> Result<Vec<u32>, String> {
    if max_page == 0 {
        return Err("PDF tidak memiliki halaman.".to_string());
    }
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("Masukkan nomor halaman, contoh: 1-3, 5, 8".to_string());
    }

    let mut result = Vec::new();
    for raw_part in trimmed.split([',', ';']) {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = part.split_once('-') {
            let start = parse_single_page(start_s, max_page)?;
            let end = parse_single_page(end_s, max_page)?;
            if start <= end {
                for p in start..=end {
                    result.push(p);
                }
            } else {
                for p in (end..=start).rev() {
                    result.push(p);
                }
            }
        } else {
            result.push(parse_single_page(part, max_page)?);
        }
    }

    if result.is_empty() {
        return Err("Tidak ada halaman valid yang ditemukan.".to_string());
    }
    Ok(result)
}

/// Parses split ranges like "1-3, 4-6, 7-end" into separate groups of page numbers.
pub fn parse_split_ranges(spec: &str, max_page: u32) -> Result<Vec<Vec<u32>>, String> {
    if max_page == 0 {
        return Err("PDF tidak memiliki halaman.".to_string());
    }
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("Masukkan rentang halaman, contoh: 1-3, 4-6".to_string());
    }

    let mut groups = Vec::new();
    for raw_part in trimmed.split([',', ';']) {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        let pages = parse_page_spec(part, max_page)?;
        groups.push(pages);
    }

    if groups.is_empty() {
        return Err("Rentang halaman tidak valid.".to_string());
    }
    Ok(groups)
}

fn parse_single_page(token: &str, max_page: u32) -> Result<u32, String> {
    let t = token.trim().to_ascii_lowercase();
    if t == "end" || t == "last" || t == "akhir" {
        return Ok(max_page);
    }
    let num: u32 = t
        .parse()
        .map_err(|_| format!("Nomor halaman tidak valid: '{token}'"))?;
    if num < 1 || num > max_page {
        return Err(format!(
            "Halaman {num} di luar jangkauan (1..={max_page})."
        ));
    }
    Ok(num)
}

/// Loads a PDF document and automatically unlocks empty-password encrypted PDFs.
fn load_pdf(path: &Path) -> Result<Document, String> {
    let mut doc = Document::load_mem(&read_input(path)?)
        .map_err(|e| format!("Gagal membuka '{}': {e}", path.display()))?;
    if doc.is_encrypted() {
        if doc.decrypt("").is_err() {
            return Err(format!(
                "File '{}' terkunci password. Gunakan fitur 'Buka Password' terlebih dahulu.",
                path.display()
            ));
        }
    }
    Ok(doc)
}

pub fn document_bookmarks(path: &Path) -> Result<Vec<(usize, String)>, String> {
    let doc = open_structured_pdf(path)?;
    Ok(pdfcraft_organize::bookmarks(&doc)
        .into_iter()
        .filter_map(|bookmark| {
            let page = bookmark.page?;
            Some((
                page + 1,
                format!(
                    "{}{}",
                    "  ".repeat(bookmark.path.len().saturating_sub(1)),
                    bookmark.title
                ),
            ))
        })
        .collect())
}

pub fn search_pages(path: &Path, query: &str) -> Result<Vec<(u32, String)>, String> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Err("Masukkan teks yang ingin dicari.".to_owned());
    }
    let doc = load_pdf(path)?;
    let mut matches = Vec::new();
    for number in doc.get_pages().keys() {
        let Ok(text) = doc.extract_text(&[*number]) else {
            continue;
        };
        let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(matched) = normalized.to_lowercase().find(&query) {
            let snippet: String = normalized
                .char_indices()
                .skip_while(|(offset, _)| *offset + 40 < matched)
                .map(|(_, character)| character)
                .take(140)
                .collect();
            matches.push((*number, snippet));
        }
    }
    Ok(matches)
}

/// Flattens inheritable attributes (/MediaBox, /CropBox, /Resources, /Rotate) from
/// ancestor /Pages nodes directly onto each /Page dictionary so pages stay intact
/// when reparented during merge/split/reorder.
fn flatten_inherited_page_attrs(doc: &mut Document) {
    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let inheritable_keys: [&[u8]; 4] = [b"MediaBox", b"CropBox", b"Resources", b"Rotate"];

    for page_id in page_ids {
        let mut missing: Vec<&[u8]> = Vec::new();
        if let Ok(page_dict) = doc.get_dictionary(page_id) {
            for &key in &inheritable_keys {
                if !page_dict.has(key) {
                    missing.push(key);
                }
            }
        }
        if missing.is_empty() {
            continue;
        }

        let mut inherited: Vec<(&[u8], Object)> = Vec::new();
        let mut current = page_id;
        let mut depth = 0;
        while depth < 32 && !missing.is_empty() {
            depth += 1;
            let parent_id = match doc
                .get_dictionary(current)
                .ok()
                .and_then(|d| d.get(b"Parent").ok())
                .and_then(|o| o.as_reference().ok())
            {
                Some(pid) => pid,
                None => break,
            };
            if let Ok(parent_dict) = doc.get_dictionary(parent_id) {
                let mut still_missing = Vec::new();
                for key in missing {
                    if let Ok(val) = parent_dict.get(key) {
                        inherited.push((key, val.clone()));
                    } else {
                        still_missing.push(key);
                    }
                }
                missing = still_missing;
            } else {
                break;
            }
            current = parent_id;
        }

        if !inherited.is_empty() {
            if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
                for (key, val) in inherited {
                    page_dict.set(key, val);
                }
            }
        }
    }
}

/// Rebuilds the document's /Pages tree with the specified 1-indexed page numbers in exact order.
/// Supports subsetting, reordering, reversing, and duplicating pages.
fn rebuild_with_page_order(doc: &mut Document, page_numbers: &[u32]) -> Result<(), String> {
    flatten_inherited_page_attrs(doc);
    let pages_map = doc.get_pages();

    let pages_root_id = doc
        .catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(|o| o.as_reference())
        .map_err(|e| format!("Struktur PDF tidak valid (Pages root tidak ditemukan): {e}"))?;

    let mut used_ids: HashSet<ObjectId> = HashSet::new();
    let mut new_kids: Vec<Object> = Vec::with_capacity(page_numbers.len());

    for &page_num in page_numbers {
        let orig_id = *pages_map
            .get(&page_num)
            .ok_or_else(|| format!("Halaman {page_num} tidak ditemukan."))?;

        let target_id = if used_ids.insert(orig_id) {
            orig_id
        } else {
            // Duplicate page: clone the page dictionary to a new ObjectId
            let cloned_dict = doc
                .get_dictionary(orig_id)
                .map_err(|e| format!("Gagal menyalin halaman {page_num}: {e}"))?
                .clone();
            doc.add_object(Object::Dictionary(cloned_dict))
        };

        if let Ok(page_dict) = doc.get_dictionary_mut(target_id) {
            page_dict.set("Parent", Object::Reference(pages_root_id));
        }
        new_kids.push(Object::Reference(target_id));
    }

    if let Ok(pages_dict) = doc.get_dictionary_mut(pages_root_id) {
        pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
        pages_dict.set("Count", Object::Integer(new_kids.len() as i64));
        pages_dict.set("Kids", Object::Array(new_kids));
    } else {
        return Err("Gagal memperbarui daftar halaman.".to_string());
    }

    doc.prune_objects();
    doc.renumber_objects();
    Ok(())
}

/// 1. Merge multiple PDFs into one output PDF.
pub fn merge_pdfs(inputs: &[PathBuf], output: &Path) -> Result<String, String> {
    if inputs.len() < 2 {
        return Err("Pilih minimal 2 file PDF untuk digabungkan.".to_string());
    }

    let mut combiner = pdfcraft_organize::Combiner::new();
    for path in inputs {
        let doc = open_structured_pdf(path)?;
        let title = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Dokumen");
        combiner
            .add(title, &doc, None)
            .map_err(|e| format!("Gagal menggabungkan '{}': {e}", path.display()))?;
    }
    let combined = combiner
        .finish()
        .map_err(|e| format!("Gagal menggabungkan PDF: {e}"))?;
    let page_count = pdfcraft_organize::page_count(&combined).map_err(|e| e.to_string())?;
    if page_count == 0 {
        return Err("Tidak ada halaman pada file yang dipilih.".to_owned());
    }
    save_structured_pdf(&combined, output)?;
    Ok(format!(
        "Berhasil menggabungkan {} file ({page_count} halaman) ke {}",
        inputs.len(),
        output.display(),
    ))
}

/// 2. Split PDF into multiple files in `output_dir`.
pub fn split_pdf(
    input: &Path,
    mode: &SplitMode,
    output_dir: &Path,
) -> Result<(Vec<PathBuf>, String), String> {
    let base_doc = open_structured_pdf(input)?;
    let total_pages = pdfcraft_organize::page_count(&base_doc).map_err(|e| e.to_string())? as u32;
    if total_pages == 0 {
        return Err("PDF tidak memiliki halaman.".to_string());
    }

    let groups: Vec<Vec<u32>> = match mode {
        SplitMode::ByRanges(spec) => parse_split_ranges(spec, total_pages)?,
        SplitMode::EveryNPages(n) => {
            if *n == 0 {
                return Err("Jumlah halaman per file harus minimal 1.".to_string());
            }
            let mut g = Vec::new();
            let mut start = 1;
            while start <= total_pages {
                let end = start.saturating_add(n - 1).min(total_pages);
                g.push((start..=end).collect());
                start = end + 1;
            }
            g
        }
        SplitMode::EveryPage => (1..=total_pages).map(|p| vec![p]).collect(),
    };

    std::fs::create_dir_all(output_dir).map_err(|e| format!("Gagal membuat folder output: {e}"))?;

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");

    let mut created_files = Vec::with_capacity(groups.len());
    for (idx, pages) in groups.iter().enumerate() {
        let zero_based: Vec<_> = pages.iter().map(|&page| (page - 1) as usize).collect();
        let out_path = build_unique_output_path(output_dir, stem, &format!("part{:02}", idx + 1));
        let part = pdfcraft_organize::extract_pages(&base_doc, &zero_based)
            .map_err(|e| format!("Gagal membuat bagian {}: {e}", idx + 1))
            .and_then(|part| save_structured_pdf(&part, &out_path));
        if let Err(error) = part {
            let cleanup: Vec<_> = created_files
                .iter()
                .filter_map(|path| {
                    std::fs::remove_file(path)
                        .err()
                        .map(|e| format!("{path:?}: {e}"))
                })
                .collect();
            return if cleanup.is_empty() {
                Err(error)
            } else {
                Err(format!(
                    "{error}. Bagian yang gagal dibersihkan: {}",
                    cleanup.join(", ")
                ))
            };
        }
        created_files.push(out_path);
    }

    let msg = format!(
        "Berhasil memisahkan PDF ({total_pages} halaman) menjadi {} file di {}",
        created_files.len(),
        output_dir.display()
    );
    Ok((created_files, msg))
}

/// 3. Remove specified pages from a PDF.
pub fn remove_pages(input: &Path, page_spec: &str, output: &Path) -> Result<String, String> {
    let mut doc = load_pdf(input)?;
    let total = doc.get_pages().len() as u32;
    let to_remove: HashSet<u32> = parse_page_spec(page_spec, total)?.into_iter().collect();

    let kept: Vec<u32> = (1..=total).filter(|p| !to_remove.contains(p)).collect();
    if kept.is_empty() {
        return Err("Tidak dapat menghapus semua halaman PDF.".to_string());
    }

    rebuild_with_page_order(&mut doc, &kept)?;
    doc.compress();
    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil menghapus {} halaman. Sisa {} halaman disimpan ke {}",
        to_remove.len(),
        kept.len(),
        output.display()
    ))
}

/// 4. Extract or reorder pages according to `page_spec`.
pub fn extract_or_reorder_pages(
    input: &Path,
    page_spec: &str,
    output: &Path,
) -> Result<String, String> {
    let mut doc = load_pdf(input)?;
    let total = doc.get_pages().len() as u32;
    let selected = parse_page_spec(page_spec, total)?;

    rebuild_with_page_order(&mut doc, &selected)?;
    doc.compress();
    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil mengekstrak/mengatur {} halaman ke {}",
        selected.len(),
        output.display()
    ))
}

/// 5. Reverse all pages in a PDF.
pub fn reverse_pages(input: &Path, output: &Path) -> Result<String, String> {
    let mut doc = load_pdf(input)?;
    let total = doc.get_pages().len() as u32;
    if total == 0 {
        return Err("PDF tidak memiliki halaman.".to_string());
    }
    let reversed: Vec<u32> = (1..=total).rev().collect();
    rebuild_with_page_order(&mut doc, &reversed)?;
    doc.compress();
    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil membalik urutan {total} halaman ke {}",
        output.display()
    ))
}

/// 6. Rotate pages by `angle` degrees clockwise (90, 180, 270).
pub fn rotate_pdf(
    input: &Path,
    angle: i64,
    page_spec: Option<&str>,
    output: &Path,
) -> Result<String, String> {
    let mut doc = load_pdf(input)?;
    flatten_inherited_page_attrs(&mut doc);
    let pages_map = doc.get_pages();
    let total = pages_map.len() as u32;
    if total == 0 {
        return Err("PDF tidak memiliki halaman.".to_string());
    }

    let targets: Vec<u32> = match page_spec.map(str::trim).filter(|s| !s.is_empty()) {
        Some(spec) => parse_page_spec(spec, total)?,
        None => (1..=total).collect(),
    };

    let target_set: HashSet<u32> = targets.into_iter().collect();
    for page_num in &target_set {
        if let Some(&page_id) = pages_map.get(page_num) {
            if let Ok(dict) = doc.get_dictionary_mut(page_id) {
                let current_rot = dict
                    .get(b"Rotate")
                    .ok()
                    .and_then(|o| o.as_i64().ok())
                    .unwrap_or(0);
                let new_rot = (current_rot + angle).rem_euclid(360);
                dict.set("Rotate", Object::Integer(new_rot));
            }
        }
    }

    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil memutar {} halaman sebesar {}° ke {}",
        target_set.len(),
        angle,
        output.display()
    ))
}

/// 7. Compress PDF using pure-Rust stream FlateDecode compression and object pruning.
pub fn compress_pdf(input: &Path, output: &Path) -> Result<CompressReport, String> {
    let original_bytes = std::fs::metadata(input)
        .map_err(|e| format!("Gagal membaca ukuran file: {e}"))?
        .len();

    let mut doc = load_pdf(input)?;
    let page_count = doc.get_pages().len();

    doc.delete_zero_length_streams();
    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();

    let compressed_bytes = save_pdf_checked(&mut doc, output)?;

    Ok(CompressReport {
        original_bytes,
        compressed_bytes,
        page_count,
    })
}

/// Helper: get page MediaBox (x0, y0, width, height) in PDF points.
fn get_page_box(doc: &Document, page_id: ObjectId) -> (f32, f32, f32, f32) {
    if let Ok(dict) = doc.get_dictionary(page_id) {
        if let Ok(mb) = dict.get(b"MediaBox").or_else(|_| dict.get(b"CropBox")) {
            let resolved = match mb {
                Object::Reference(r) => doc.get_object(*r).ok(),
                other => Some(other),
            };
            if let Some(Object::Array(arr)) = resolved {
                if arr.len() >= 4 {
                    let nums: Vec<f32> = arr
                        .iter()
                        .take(4)
                        .filter_map(|o| match o {
                            Object::Real(f) => Some(*f),
                            Object::Integer(i) => Some(*i as f32),
                            _ => None,
                        })
                        .collect();
                    if nums.len() == 4 {
                        let w = (nums[2] - nums[0]).abs();
                        let h = (nums[3] - nums[1]).abs();
                        if w > 1.0 && h > 1.0 {
                            return (nums[0].min(nums[2]), nums[1].min(nums[3]), w, h);
                        }
                    }
                }
            }
        }
    }
    (0.0, 0.0, 595.28, 841.89) // Default A4
}

fn escape_pdf_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

/// Ensure a page has its own mutable /Resources dictionary (not a shared reference),
/// then insert font and optional ExtGState entries.
fn ensure_page_resources(
    doc: &mut Document,
    page_id: ObjectId,
    font_key: &str,
    font_id: ObjectId,
    gstate: Option<(&str, ObjectId)>,
) -> Result<(), String> {
    let existing_res = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Resources").ok())
        .cloned();

    let mut res_dict = match existing_res {
        Some(Object::Dictionary(d)) => d,
        Some(Object::Reference(r)) => doc
            .get_dictionary(r)
            .map(|d| d.clone())
            .unwrap_or_else(|_| Dictionary::new()),
        _ => Dictionary::new(),
    };

    // Font sub-dictionary
    let mut font_dict = match res_dict.get(b"Font").ok().cloned() {
        Some(Object::Dictionary(d)) => d,
        Some(Object::Reference(r)) => doc
            .get_dictionary(r)
            .map(|d| d.clone())
            .unwrap_or_else(|_| Dictionary::new()),
        _ => Dictionary::new(),
    };
    font_dict.set(font_key, Object::Reference(font_id));
    res_dict.set("Font", Object::Dictionary(font_dict));

    // Optional ExtGState sub-dictionary
    if let Some((gs_key, gs_id)) = gstate {
        let mut gs_dict = match res_dict.get(b"ExtGState").ok().cloned() {
            Some(Object::Dictionary(d)) => d,
            Some(Object::Reference(r)) => doc
                .get_dictionary(r)
                .map(|d| d.clone())
                .unwrap_or_else(|_| Dictionary::new()),
            _ => Dictionary::new(),
        };
        gs_dict.set(gs_key, Object::Reference(gs_id));
        res_dict.set("ExtGState", Object::Dictionary(gs_dict));
    }

    let page_dict = doc
        .get_dictionary_mut(page_id)
        .map_err(|e| format!("Gagal mengakses halaman: {e}"))?;
    page_dict.set("Resources", Object::Dictionary(res_dict));
    Ok(())
}

/// Appends a raw PDF content stream to a page's /Contents.
fn append_content_stream(
    doc: &mut Document,
    page_id: ObjectId,
    content_bytes: Vec<u8>,
) -> Result<(), String> {
    let new_stream_id = doc.add_object(Stream::new(Dictionary::new(), content_bytes));
    let existing = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Contents").ok())
        .cloned();

    let new_contents = match existing {
        Some(Object::Reference(r)) => {
            if let Ok(Object::Array(mut arr)) = doc.get_object(r).cloned() {
                arr.push(Object::Reference(new_stream_id));
                Object::Array(arr)
            } else {
                Object::Array(vec![Object::Reference(r), Object::Reference(new_stream_id)])
            }
        }
        Some(Object::Array(mut arr)) => {
            arr.push(Object::Reference(new_stream_id));
            Object::Array(arr)
        }
        _ => Object::Reference(new_stream_id),
    };

    let page_dict = doc
        .get_dictionary_mut(page_id)
        .map_err(|e| format!("Gagal memperbarui Contents: {e}"))?;
    page_dict.set("Contents", new_contents);
    Ok(())
}

fn add_helvetica_font(doc: &mut Document, bold: bool) -> ObjectId {
    let mut font = Dictionary::new();
    font.set("Type", Object::Name(b"Font".to_vec()));
    font.set("Subtype", Object::Name(b"Type1".to_vec()));
    font.set(
        "BaseFont",
        Object::Name(if bold {
            b"Helvetica-Bold".to_vec()
        } else {
            b"Helvetica".to_vec()
        }),
    );
    font.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
    doc.add_object(Object::Dictionary(font))
}

/// 8. Add page numbers to a PDF.
pub fn add_page_numbers(
    input: &Path,
    opts: &PageNumberOptions,
    output: &Path,
) -> Result<String, String> {
    let mut doc = load_pdf(input)?;
    flatten_inherited_page_attrs(&mut doc);
    let pages = doc.get_pages();
    let total_pages = pages.len() as u32;
    if total_pages == 0 {
        return Err("PDF tidak memiliki halaman.".to_string());
    }

    let font_id = add_helvetica_font(&mut doc, false);
    let mut stamped = 0usize;

    for (idx, (_, page_id)) in pages.into_iter().enumerate() {
        if opts.skip_first_page && idx == 0 {
            continue;
        }
        let num = opts.start_number + idx as u32;
        let total_display = opts.start_number + total_pages - 1;
        let label = opts.format.format(num, total_display);
        let escaped = escape_pdf_literal(&label);

        let (x0, y0, width, height) = get_page_box(&doc, page_id);
        let approx_text_w = label.len() as f32 * opts.font_size * 0.52;
        let margin = opts.margin.max(6.0);

        let x = match opts.position {
            Position::TopLeft | Position::BottomLeft => x0 + margin,
            Position::TopCenter | Position::BottomCenter => x0 + (width - approx_text_w) * 0.5,
            Position::TopRight | Position::BottomRight => x0 + width - margin - approx_text_w,
        };
        let y = match opts.position {
            Position::BottomLeft | Position::BottomCenter | Position::BottomRight => y0 + margin,
            Position::TopLeft | Position::TopCenter | Position::TopRight => {
                y0 + height - margin - opts.font_size
            }
        };

        ensure_page_resources(&mut doc, page_id, "F_VITO_NUM", font_id, None)?;
        let stream = format!(
            "q\nBT\n/F_VITO_NUM {:.2} Tf\n0.2 0.2 0.2 rg\n1 0 0 1 {:.2} {:.2} Tm\n({}) Tj\nET\nQ\n",
            opts.font_size, x, y, escaped
        );
        append_content_stream(&mut doc, page_id, stream.into_bytes())?;
        stamped += 1;
    }

    doc.compress();
    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil menambahkan nomor halaman ke {stamped} halaman di {}",
        output.display()
    ))
}

/// 9. Add a text watermark to every page of a PDF.
pub fn add_watermark(
    input: &Path,
    opts: &WatermarkOptions,
    output: &Path,
) -> Result<String, String> {
    if opts.text.trim().is_empty() {
        return Err("Teks watermark tidak boleh kosong.".to_string());
    }

    let mut doc = load_pdf(input)?;
    flatten_inherited_page_attrs(&mut doc);
    let pages = doc.get_pages();
    let total_pages = pages.len();
    if total_pages == 0 {
        return Err("PDF tidak memiliki halaman.".to_string());
    }

    let font_id = add_helvetica_font(&mut doc, true);
    let opacity = opts.opacity.clamp(0.05, 1.0);
    let mut gs = Dictionary::new();
    gs.set("Type", Object::Name(b"ExtGState".to_vec()));
    gs.set("ca", Object::Real(opacity));
    gs.set("CA", Object::Real(opacity));
    let gs_id = doc.add_object(Object::Dictionary(gs));

    let escaped = escape_pdf_literal(opts.text.trim());
    let approx_text_w = opts.text.trim().len() as f32 * opts.font_size * 0.56;

    for (_, page_id) in pages {
        let (x0, y0, width, height) = get_page_box(&doc, page_id);
        let (angle_deg, cx, cy) = match opts.placement {
            WatermarkPlacement::CenterDiagonal => {
                (opts.angle_deg, x0 + width * 0.5, y0 + height * 0.5)
            }
            WatermarkPlacement::CenterHorizontal => (0.0, x0 + width * 0.5, y0 + height * 0.5),
            WatermarkPlacement::TopHeader => (0.0, x0 + width * 0.5, y0 + height - 36.0),
            WatermarkPlacement::BottomFooter => (0.0, x0 + width * 0.5, y0 + 28.0),
        };

        let rad = angle_deg.to_radians();
        let cos = rad.cos();
        let sin = rad.sin();
        // Offset so text is centered at (cx, cy)
        let half_w = approx_text_w * 0.5;
        let half_h = opts.font_size * 0.35;
        let tx = cx - (half_w * cos - half_h * sin);
        let ty = cy - (half_w * sin + half_h * cos);

        ensure_page_resources(
            &mut doc,
            page_id,
            "F_VITO_WM",
            font_id,
            Some(("GS_VITO_WM", gs_id)),
        )?;

        let [r, g, b] = opts.color;
        let stream = format!(
            "q\n/GS_VITO_WM gs\nBT\n/F_VITO_WM {:.2} Tf\n{:.3} {:.3} {:.3} rg\n{:.4} {:.4} {:.4} {:.4} {:.2} {:.2} Tm\n({}) Tj\nET\nQ\n",
            opts.font_size, r, g, b, cos, sin, -sin, cos, tx, ty, escaped
        );
        append_content_stream(&mut doc, page_id, stream.into_bytes())?;
    }

    doc.compress();
    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil menambahkan watermark ke {total_pages} halaman di {}",
        output.display()
    ))
}

/// 10. Convert images (JPG/PNG/BMP/WebP) into a single PDF.
pub(crate) fn decode_image(path: &Path) -> Result<image::DynamicImage, String> {
    validate_input_file_size(path)?;
    let mut reader = image::ImageReader::open(path)
        .and_then(|reader| reader.with_guessed_format())
        .map_err(|e| format!("Gagal membuka gambar '{}': {e}", path.display()))?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(256 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|e| format!("Gagal memuat gambar '{}': {e}", path.display()))
}

pub fn images_to_pdf(
    inputs: &[PathBuf],
    page_size: ImagePageSize,
    margin_pt: f32,
    output: &Path,
) -> Result<String, String> {
    if inputs.is_empty() {
        return Err("Pilih minimal 1 file gambar.".to_string());
    }

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut page_refs: Vec<Object> = Vec::with_capacity(inputs.len());

    for (idx, path) in inputs.iter().enumerate() {
        let img = decode_image(path)?;
        let rgb = img.to_rgb8();
        let (img_w, img_h) = rgb.dimensions();
        if img_w == 0 || img_h == 0 {
            return Err(format!("Gambar '{}' memiliki ukuran 0.", path.display()));
        }

        // Check if original file is JPEG for fast direct DCTDecode embedding
        let is_jpeg = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg"))
            .unwrap_or(false);

        let image_stream = if is_jpeg {
            let raw_jpeg = std::fs::read(path)
                .map_err(|e| format!("Gagal membaca '{}': {e}", path.display()))?;
            let mut img_dict = Dictionary::new();
            img_dict.set("Type", Object::Name(b"XObject".to_vec()));
            img_dict.set("Subtype", Object::Name(b"Image".to_vec()));
            img_dict.set("Width", Object::Integer(img_w as i64));
            img_dict.set("Height", Object::Integer(img_h as i64));
            img_dict.set("ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
            img_dict.set("BitsPerComponent", Object::Integer(8));
            img_dict.set("Filter", Object::Name(b"DCTDecode".to_vec()));
            Stream::new(img_dict, raw_jpeg)
        } else {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder
                .write_all(rgb.as_raw())
                .map_err(|e| format!("Gagal kompresi gambar: {e}"))?;
            let compressed = encoder
                .finish()
                .map_err(|e| format!("Gagal menyelesaikan kompresi gambar: {e}"))?;

            let mut img_dict = Dictionary::new();
            img_dict.set("Type", Object::Name(b"XObject".to_vec()));
            img_dict.set("Subtype", Object::Name(b"Image".to_vec()));
            img_dict.set("Width", Object::Integer(img_w as i64));
            img_dict.set("Height", Object::Integer(img_h as i64));
            img_dict.set("ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
            img_dict.set("BitsPerComponent", Object::Integer(8));
            img_dict.set("Filter", Object::Name(b"FlateDecode".to_vec()));
            Stream::new(img_dict, compressed)
        };

        let img_obj_id = doc.add_object(image_stream);
        let img_name = format!("Im{}", idx + 1);

        let (page_w, page_h, draw_x, draw_y, draw_w, draw_h) = match page_size {
            ImagePageSize::FitToImage => {
                // Convert pixels to points at 72 DPI (1 px = 1 pt)
                let w = img_w as f32;
                let h = img_h as f32;
                (w, h, 0.0, 0.0, w, h)
            }
            ImagePageSize::A4Portrait => fit_image_in_page(img_w, img_h, 595.28, 841.89, margin_pt),
            ImagePageSize::A4Landscape => {
                fit_image_in_page(img_w, img_h, 841.89, 595.28, margin_pt)
            }
            ImagePageSize::LetterPortrait => {
                fit_image_in_page(img_w, img_h, 612.0, 792.0, margin_pt)
            }
        };

        let content_str = format!(
            "q\n{:.2} 0 0 {:.2} {:.2} {:.2} cm\n/{} Do\nQ\n",
            draw_w, draw_h, draw_x, draw_y, img_name
        );
        let content_id = doc.add_object(Stream::new(Dictionary::new(), content_str.into_bytes()));

        let mut xobject_dict = Dictionary::new();
        xobject_dict.set(img_name.as_bytes(), Object::Reference(img_obj_id));
        let mut resources_dict = Dictionary::new();
        resources_dict.set("XObject", Object::Dictionary(xobject_dict));

        let mut page_dict = Dictionary::new();
        page_dict.set("Type", Object::Name(b"Page".to_vec()));
        page_dict.set("Parent", Object::Reference(pages_id));
        page_dict.set(
            "MediaBox",
            Object::Array(vec![
                Object::Real(0.0),
                Object::Real(0.0),
                Object::Real(page_w),
                Object::Real(page_h),
            ]),
        );
        page_dict.set("Resources", Object::Dictionary(resources_dict));
        page_dict.set("Contents", Object::Reference(content_id));

        let page_id = doc.add_object(Object::Dictionary(page_dict));
        page_refs.push(Object::Reference(page_id));
    }

    let mut pages_dict = Dictionary::new();
    pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
    pages_dict.set("Count", Object::Integer(page_refs.len() as i64));
    pages_dict.set("Kids", Object::Array(page_refs));
    doc.objects.insert(pages_id, Object::Dictionary(pages_dict));

    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set("Type", Object::Name(b"Catalog".to_vec()));
        d.set("Pages", Object::Reference(pages_id));
        d
    }));

    doc.trailer.set("Root", Object::Reference(catalog_id));
    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil mengonversi {} gambar menjadi PDF di {}",
        inputs.len(),
        output.display()
    ))
}

fn fit_image_in_page(
    img_w: u32,
    img_h: u32,
    page_w: f32,
    page_h: f32,
    margin: f32,
) -> (f32, f32, f32, f32, f32, f32) {
    let m = margin.clamp(0.0, page_w.min(page_h) * 0.4);
    let avail_w = (page_w - 2.0 * m).max(1.0);
    let avail_h = (page_h - 2.0 * m).max(1.0);
    let scale = (avail_w / img_w as f32).min(avail_h / img_h as f32);
    let draw_w = img_w as f32 * scale;
    let draw_h = img_h as f32 * scale;
    let draw_x = (page_w - draw_w) * 0.5;
    let draw_y = (page_h - draw_h) * 0.5;
    (page_w, page_h, draw_x, draw_y, draw_w, draw_h)
}

/// 11. Unlock (decrypt) a password-protected PDF.
pub fn unlock_pdf(input: &Path, password: &str, output: &Path) -> Result<String, String> {
    let mut doc = Document::load_mem(&read_input(input)?)
        .map_err(|e| format!("Gagal membuka '{}': {e}", input.display()))?;

    if !doc.is_encrypted() {
        save_pdf_checked(&mut doc, output)?;
        return Ok(format!(
            "PDF tidak terenkripsi; salinan disimpan ke {}",
            output.display()
        ));
    }

    doc.decrypt(password)
        .map_err(|e| format!("Password salah atau gagal mendekripsi PDF: {e}"))?;

    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil membuka kunci password PDF ke {}",
        output.display()
    ))
}

/// 12. Read PDF info & metadata.
pub fn get_pdf_info(input: &Path) -> Result<PdfInfo, String> {
    let bytes = read_input(input)?;
    let mut doc = Document::load_mem(&bytes).map_err(|e| format!("Gagal membuka PDF: {e}"))?;
    let encrypted = doc.is_encrypted();
    if encrypted {
        let _ = doc.decrypt("");
    }
    Ok(pdf_info(&doc, bytes.len() as u64, encrypted))
}

fn pdf_info(doc: &Document, file_size: u64, is_encrypted: bool) -> PdfInfo {
    let pages = doc.get_pages();
    let page_count = pages.len();
    let first_page_size_pt = pages.values().next().map(|&pid| {
        let (_, _, w, h) = get_page_box(doc, pid);
        (w, h)
    });

    let metadata = extract_metadata(doc);

    PdfInfo {
        file_size,
        version: doc.version.clone(),
        page_count,
        is_encrypted,
        first_page_size_pt,
        metadata,
    }
}

fn extract_metadata(doc: &Document) -> PdfMetadata {
    let mut meta = PdfMetadata::default();
    let info_dict = doc
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|o| match o {
            Object::Reference(r) => doc.get_dictionary(*r).ok(),
            Object::Dictionary(d) => Some(d),
            _ => None,
        });

    if let Some(d) = info_dict {
        meta.title = get_pdf_string(d, b"Title");
        meta.author = get_pdf_string(d, b"Author");
        meta.subject = get_pdf_string(d, b"Subject");
        meta.keywords = get_pdf_string(d, b"Keywords");
        meta.creator = get_pdf_string(d, b"Creator");
    }
    meta
}

fn get_pdf_string(dict: &Dictionary, key: &[u8]) -> String {
    match dict.get(key) {
        Ok(Object::String(bytes, _)) => {
            // Handle UTF-16BE BOM (FE FF) or Latin1/UTF-8
            if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
                let u16s: Vec<u16> = bytes[2..]
                    .chunks_exact(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                String::from_utf16_lossy(&u16s)
            } else {
                String::from_utf8_lossy(bytes).into_owned()
            }
        }
        _ => String::new(),
    }
}

/// 13. Update PDF metadata (/Info dictionary).
pub fn update_metadata(
    input: &Path,
    meta: &PdfMetadata,
    output: &Path,
) -> Result<String, String> {
    let mut doc = load_pdf(input)?;

    let mut info_dict = doc
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|o| match o {
            Object::Reference(r) => doc.get_dictionary(*r).ok().cloned(),
            Object::Dictionary(d) => Some(d.clone()),
            _ => None,
        })
        .unwrap_or_else(Dictionary::new);

    let set_field = |d: &mut Dictionary, key: &str, val: &str| {
        if val.trim().is_empty() {
            d.remove(key.as_bytes());
        } else {
            d.set(key, Object::string_literal(val.trim()));
        }
    };

    set_field(&mut info_dict, "Title", &meta.title);
    set_field(&mut info_dict, "Author", &meta.author);
    set_field(&mut info_dict, "Subject", &meta.subject);
    set_field(&mut info_dict, "Keywords", &meta.keywords);
    set_field(&mut info_dict, "Creator", &meta.creator);
    info_dict.set("Producer", Object::string_literal("VitoPDF (Rust)"));

    let info_id = doc.add_object(Object::Dictionary(info_dict));
    doc.trailer.set("Info", Object::Reference(info_id));

    save_pdf_checked(&mut doc, output)?;

    Ok(format!(
        "Berhasil memperbarui metadata PDF ke {}",
        output.display()
    ))
}

/// Creates a simple valid sample PDF with `num_pages` pages (useful for tests).
#[cfg(test)]
pub fn create_sample_pdf(path: &Path, num_pages: u32, prefix: &str) -> Result<(), String> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = add_helvetica_font(&mut doc, false);
    let mut kids = Vec::new();

    for i in 1..=num_pages {
        let content = format!(
            "BT /F1 20 Tf 72 720 Td ({} - Page {}) Tj ET\n",
            escape_pdf_literal(prefix),
            i
        );
        let content_id = doc.add_object(Stream::new(Dictionary::new(), content.into_bytes()));

        let mut font_dict = Dictionary::new();
        font_dict.set("F1", Object::Reference(font_id));
        let mut res_dict = Dictionary::new();
        res_dict.set("Font", Object::Dictionary(font_dict));

        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set(
            "MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(595),
                Object::Integer(842),
            ]),
        );
        page.set("Resources", Object::Dictionary(res_dict));
        page.set("Contents", Object::Reference(content_id));

        let page_id = doc.add_object(Object::Dictionary(page));
        kids.push(Object::Reference(page_id));
    }

    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Count", Object::Integer(kids.len() as i64));
    pages.set("Kids", Object::Array(kids));
    doc.objects.insert(pages_id, Object::Dictionary(pages));

    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set("Type", Object::Name(b"Catalog".to_vec()));
        d.set("Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set("Root", Object::Reference(catalog_id));
    doc.save(path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_test_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vitopdf_test_{name}_{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_parse_page_spec() {
        assert_eq!(parse_page_spec("1-3, 5", 10).unwrap(), vec![1, 2, 3, 5]);
        assert_eq!(parse_page_spec("3, 1, 2", 5).unwrap(), vec![3, 1, 2]);
        assert_eq!(parse_page_spec("8-end", 10).unwrap(), vec![8, 9, 10]);
        assert_eq!(parse_page_spec("3-1", 5).unwrap(), vec![3, 2, 1]);
        assert!(parse_page_spec("0", 5).is_err());
        assert!(parse_page_spec("6", 5).is_err());
    }

    #[test]
    fn test_merge_and_split_pdfs() {
        let dir = temp_test_dir("merge_split");
        let a = dir.join("a.pdf");
        let b = dir.join("b.pdf");
        let merged = dir.join("merged.pdf");

        create_sample_pdf(&a, 2, "DocA").unwrap();
        create_sample_pdf(&b, 3, "DocB").unwrap();

        merge_pdfs(&[a, b], &merged).unwrap();
        let info = get_pdf_info(&merged).unwrap();
        assert_eq!(info.page_count, 5);

        let split_dir = dir.join("split_out");
        let (parts, _) = split_pdf(
            &merged,
            &SplitMode::ByRanges("1-2, 3-end".to_string()),
            &split_dir,
        )
        .unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(get_pdf_info(&parts[0]).unwrap().page_count, 2);
        assert_eq!(get_pdf_info(&parts[1]).unwrap().page_count, 3);

        let split_every = dir.join("split_every");
        let (every_parts, _) =
            split_pdf(&merged, &SplitMode::EveryNPages(2), &split_every).unwrap();
        assert_eq!(every_parts.len(), 3);
        assert_eq!(get_pdf_info(&every_parts[2]).unwrap().page_count, 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn add_document_structure(path: &Path) {
        use lopdf::dictionary;

        let mut doc = Document::load(path).unwrap();
        let page = doc.get_pages()[&1];
        let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();

        let outlines = doc.new_object_id();
        let bookmark = doc.add_object(dictionary! {
            "Title" => Object::string_literal("Tinjauan"),
            "Parent" => outlines,
            "Dest" => vec![Object::Reference(page), Object::Name(b"Fit".to_vec())],
        });
        doc.objects.insert(
            outlines,
            Object::Dictionary(dictionary! {
                "Type" => "Outlines", "First" => bookmark, "Last" => bookmark, "Count" => 1,
            }),
        );

        let widget = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx",
            "T" => Object::string_literal("nama"),
            "V" => Object::string_literal("Rafael"),
            "P" => page,
            "Rect" => vec![0.into(), 10.into(), 100.into(), 25.into()],
        });
        let link = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Link",
            "Rect" => vec![0.into(), 30.into(), 100.into(), 45.into()],
            "Dest" => Object::string_literal("awal"),
        });
        doc.get_dictionary_mut(page).unwrap().set(
            "Annots",
            vec![Object::Reference(widget), Object::Reference(link)],
        );

        let attachment = doc.add_object(Stream::new(
            dictionary! { "Type" => "EmbeddedFile" },
            b"lampiran".to_vec(),
        ));
        let file = doc.add_object(dictionary! {
            "Type" => "Filespec",
            "F" => Object::string_literal("catatan.txt"),
            "EF" => dictionary! { "F" => attachment },
        });
        let catalog = doc.get_dictionary_mut(root).unwrap();
        catalog.set("Outlines", outlines);
        catalog.set(
            "AcroForm",
            dictionary! { "Fields" => vec![Object::Reference(widget)] },
        );
        catalog.set(
            "Names",
            dictionary! {
                "EmbeddedFiles" => dictionary! {
                    "Names" => vec![Object::string_literal("catatan.txt"), Object::Reference(file)],
                },
                "Dests" => dictionary! {
                    "Names" => vec![
                        Object::string_literal("awal"),
                        Object::Dictionary(dictionary! {
                            "D" => vec![Object::Reference(page), Object::Name(b"Fit".to_vec())],
                        }),
                    ],
                },
            },
        );
        doc.save(path).unwrap();
    }

    #[test]
    fn merge_keeps_bookmarks_form_fields_attachments_and_named_links() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("sumber-a.pdf");
        let second = dir.path().join("sumber-b.pdf");
        let output = dir.path().join("gabungan.pdf");
        for input in [&first, &second] {
            create_sample_pdf(input, 1, "Sumber").unwrap();
            add_document_structure(input);
        }
        merge_pdfs(&[first, second], &output).unwrap();
        let bookmarks = document_bookmarks(&output).unwrap();
        assert_eq!(bookmarks.len(), 4);
        assert_eq!(bookmarks[1], (1, "  Tinjauan".into()));
        assert_eq!(bookmarks[3], (2, "  Tinjauan".into()));

        let result = Document::load(output).unwrap();
        let catalog = result.catalog().unwrap();
        let resolve = |object: &Object| match object {
            Object::Reference(id) => result.get_object(*id).unwrap().clone(),
            other => other.clone(),
        };
        let form = resolve(catalog.get(b"AcroForm").unwrap());
        let fields: Vec<_> = form
            .as_dict()
            .unwrap()
            .get(b"Fields")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|field| {
                resolve(field)
                    .as_dict()
                    .unwrap()
                    .get(b"T")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_vec()
            })
            .collect();
        assert_eq!(fields.len(), 2);
        assert_ne!(fields[0], fields[1]);

        let names = resolve(catalog.get(b"Names").unwrap());
        let attachments = resolve(names.as_dict().unwrap().get(b"EmbeddedFiles").unwrap());
        assert_eq!(
            attachments
                .as_dict()
                .unwrap()
                .get(b"Names")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            4
        );

        for page in result.get_pages().into_values() {
            let annots = resolve(result.get_dictionary(page).unwrap().get(b"Annots").unwrap());
            let link = annots
                .as_array()
                .unwrap()
                .iter()
                .map(resolve)
                .find(|annot| {
                    annot
                        .as_dict()
                        .unwrap()
                        .get(b"Subtype")
                        .unwrap()
                        .as_name()
                        .unwrap()
                        == b"Link"
                })
                .unwrap();
            assert_eq!(
                link.as_dict()
                    .unwrap()
                    .get(b"Dest")
                    .unwrap()
                    .as_array()
                    .unwrap()[0]
                    .as_reference()
                    .unwrap(),
                page
            );
        }
    }

    #[test]
    fn output_accepts_more_than_five_mib_and_never_clobbers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("large.pdf");
        let size = publish_pdf(&path, |writer| {
            writer.write_all(b"%PDF-1.7\n")?;
            writer.set_len(6 * 1024 * 1024)
        })
        .unwrap();
        assert_eq!(size, 6 * 1024 * 1024);
        assert!(publish_pdf(&path, |writer| writer.write_all(b"%PDF-1.7")).is_err());
        assert_eq!(std::fs::metadata(&path).unwrap().len(), size);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn test_remove_extract_reorder_reverse() {
        let dir = temp_test_dir("pages_ops");
        let src = dir.join("src.pdf");
        create_sample_pdf(&src, 5, "Sample").unwrap();

        let removed = dir.join("removed.pdf");
        remove_pages(&src, "2, 4", &removed).unwrap();
        assert_eq!(get_pdf_info(&removed).unwrap().page_count, 3);

        let extracted = dir.join("extracted.pdf");
        extract_or_reorder_pages(&src, "5, 1, 1, 3", &extracted).unwrap();
        assert_eq!(get_pdf_info(&extracted).unwrap().page_count, 4);

        let reversed = dir.join("reversed.pdf");
        reverse_pages(&src, &reversed).unwrap();
        assert_eq!(get_pdf_info(&reversed).unwrap().page_count, 5);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_rotate_compress_number_watermark_metadata() {
        let dir = temp_test_dir("edit_ops");
        let src = dir.join("src.pdf");
        create_sample_pdf(&src, 3, "EditTest").unwrap();

        // Rotate
        let rotated = dir.join("rotated.pdf");
        rotate_pdf(&src, 90, Some("1, 3"), &rotated).unwrap();
        let doc = Document::load(&rotated).unwrap();
        let pages = doc.get_pages();
        let r1 = doc
            .get_dictionary(pages[&1])
            .unwrap()
            .get(b"Rotate")
            .unwrap()
            .as_i64()
            .unwrap();
        assert_eq!(r1, 90);
        assert!(doc.get_dictionary(pages[&2]).unwrap().get(b"Rotate").is_err());

        // Compress
        let compressed = dir.join("compressed.pdf");
        let rep = compress_pdf(&src, &compressed).unwrap();
        assert_eq!(rep.page_count, 3);
        assert!(rep.compressed_bytes > 0);

        // Page numbers
        let numbered = dir.join("numbered.pdf");
        add_page_numbers(&src, &PageNumberOptions::default(), &numbered).unwrap();
        assert_eq!(get_pdf_info(&numbered).unwrap().page_count, 3);

        // Watermark
        let wm = dir.join("wm.pdf");
        add_watermark(&src, &WatermarkOptions::default(), &wm).unwrap();
        assert_eq!(get_pdf_info(&wm).unwrap().page_count, 3);

        // Metadata round-trip
        let meta_out = dir.join("meta.pdf");
        let meta = PdfMetadata {
            title: "Laporan VitoPDF".to_string(),
            author: "Vito".to_string(),
            subject: "Pengujian".to_string(),
            keywords: "rust, pdf".to_string(),
            creator: "VitoPDF".to_string(),
        };
        update_metadata(&src, &meta, &meta_out).unwrap();
        let info = get_pdf_info(&meta_out).unwrap();
        assert_eq!(info.metadata.title, "Laporan VitoPDF");
        assert_eq!(info.metadata.author, "Vito");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_images_to_pdf() {
        let dir = temp_test_dir("img2pdf");
        let png_path = dir.join("sample.png");
        let jpg_path = dir.join("sample.jpg");
        let out_pdf = dir.join("out.pdf");

        let img = image::RgbImage::from_fn(64, 48, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 5) as u8, 128])
        });
        img.save(&png_path).unwrap();
        img.save(&jpg_path).unwrap();

        images_to_pdf(&[png_path, jpg_path], ImagePageSize::A4Portrait, 18.0, &out_pdf).unwrap();
        let info = get_pdf_info(&out_pdf).unwrap();
        assert_eq!(info.page_count, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_input_limit_and_output_folder_ops() {
        let dir = temp_test_dir("limit_and_folder");

        // File exactly at the input limit is allowed
        let ok_file = dir.join("at_limit.bin");
        let f_ok = std::fs::File::create(&ok_file).unwrap();
        f_ok.set_len(MAX_FILE_SIZE_BYTES).unwrap();
        assert!(validate_input_file_size(&ok_file).is_ok());

        // A file one byte above the limit is rejected
        let big_file = dir.join("too_big.pdf");
        let f_big = std::fs::File::create(&big_file).unwrap();
        f_big.set_len(MAX_FILE_SIZE_BYTES + 1).unwrap();
        assert!(validate_input_file_size(&big_file).is_err());

        // Output folder list, delete single, clear all
        let out_dir = dir.join("vitopdf_output");
        let p1 = build_unique_output_path(&out_dir, "doc", "merged");
        create_sample_pdf(&p1, 1, "One").unwrap();
        let p2 = build_unique_output_path(&out_dir, "doc", "merged");
        assert_ne!(p1, p2);
        create_sample_pdf(&p2, 1, "Two").unwrap();

        let listed = list_output_files(&out_dir);
        assert_eq!(listed.len(), 2);

        // Safe delete inside output_dir works, deleting outside output_dir is rejected
        assert!(delete_output_file_in_dir(&out_dir, &ok_file).is_err());
        delete_output_file_in_dir(&out_dir, &p1).unwrap();
        assert_eq!(list_output_files(&out_dir).len(), 1);

        let cleared = clear_output_dir(&out_dir).unwrap();
        assert_eq!(cleared, 1);
        assert!(list_output_files(&out_dir).is_empty());

        // Page previews & format_page_spec
        let preview_pdf = dir.join("preview.pdf");
        create_sample_pdf(&preview_pdf, 3, "PreviewDoc").unwrap();
        let (_, previews) = inspect_pdf(&read_input(&preview_pdf).unwrap()).unwrap();
        assert_eq!(previews.len(), 3);
        assert_eq!(previews[0].page_num, 1);
        assert!(previews[0].snippet.contains("PreviewDoc"));
        assert_eq!(format_page_spec(&[1, 2, 3, 5, 7, 8]), "1-3, 5, 7-8");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
