use super::*;

impl EditSession {
    /// Stage on the destination volume. No export can overwrite an existing file.
    pub fn export(&mut self, path: &Path) -> Result<(), String> {
        let parent = path.parent().ok_or("Folder tujuan tidak tersedia.")?;
        if path.exists() {
            return Err("Nama file sudah digunakan. Pilih nama lain.".into());
        }
        let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "docx" => {
                let dir = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
                let office = dir.path().join("export.docx");
                let result = self.command("doc_export_office", json!({"path":office}))?;
                if result["truncated_pages"]
                    .as_array()
                    .is_some_and(|v| !v.is_empty())
                {
                    return Err("Ekspor Word tidak lengkap. Pisahkan dokumen dan coba lagi.".into());
                }
                std::io::copy(
                    &mut std::fs::File::open(office).map_err(|e| e.to_string())?,
                    tmp.as_file_mut(),
                )
                .map_err(|e| e.to_string())?;
            }
            "xlsx" => {
                let mut book = rust_xlsxwriter::Workbook::new();
                let mut populated = false;
                for page in 1..=self.doc()?.info.pages.len() {
                    let info = &self.doc()?.info.pages[page - 1];
                    let rect = [0., 0., info.width, info.height];
                    let data = self.command("text_extract", json!({"pages":[page],"rect":rect}))?;
                    let text = data["pages"][0]["text"]
                        .as_str()
                        .ok_or("Ekstraksi teks gagal.")?;
                    populated |= !text.trim().is_empty();
                    let sheet = book.add_worksheet();
                    sheet
                        .set_name(format!("Halaman {page}"))
                        .map_err(|e| e.to_string())?;
                    for (row, line) in text.lines().enumerate() {
                        for (col, cell) in line.split('\t').enumerate() {
                            // Strings preserve IDs, leading zeroes and formula-like PDF text.
                            sheet
                                .write_string(
                                    row as u32,
                                    u16::try_from(col).map_err(|_| "Terlalu banyak kolom.")?,
                                    cell,
                                )
                                .map_err(|e| e.to_string())?;
                        }
                    }
                    sheet.autofit();
                }
                if !populated {
                    return Err(
                        "Tidak ada teks. Jalankan OCR pada hasil pindai terlebih dahulu.".into(),
                    );
                }
                book.save_to_writer(tmp.as_file_mut())
                    .map_err(|e| e.to_string())?;
            }
            "png" => {
                let image = self.raster(self.page, 2400.)?;
                image::write_buffer_with_format(
                    tmp.as_file_mut(),
                    &image.rgba,
                    image.width.into(),
                    image.height.into(),
                    image::ExtendedColorType::Rgba8,
                    image::ImageFormat::Png,
                )
                .map_err(|e| e.to_string())?;
            }
            _ => return Err("Pilih format DOCX, XLSX, atau PNG.".into()),
        }
        tmp.persist_noclobber(path).map_err(|e| e.to_string())?;
        Ok(())
    }
}
