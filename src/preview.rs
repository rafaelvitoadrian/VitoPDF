use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{Pdf, page::Page};
use hayro::{RenderCache, RenderSettings};
use std::path::Path;

pub struct Raster {
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}

fn rasterize<'a>(page: &'a Page<'a>, cache: &RenderCache<'a>, max_edge: u16) -> Option<Raster> {
    let (width, height) = page.render_dimensions();
    let longest_edge = width.max(height);
    if !longest_edge.is_finite() || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let scale = f32::from(max_edge) / longest_edge;
    let settings = RenderSettings {
        x_scale: scale,
        y_scale: scale,
        width: Some((width * scale).ceil().max(1.0) as u16),
        height: Some((height * scale).ceil().max(1.0) as u16),
        ..Default::default()
    };
    let pixmap = hayro::render(page, cache, &InterpreterSettings::default(), &settings);
    let mut rgba = pixmap.data_as_u8_slice().to_vec();
    // Hayro emits premultiplied pixels. Composite against white document paper.
    for color in rgba.chunks_exact_mut(4) {
        let background = 255 - color[3];
        for component in &mut color[..3] {
            *component = component.saturating_add(background);
        }
        color[3] = 255;
    }
    Some(Raster {
        width: pixmap.width(),
        height: pixmap.height(),
        rgba,
    })
}

pub fn thumbnails(bytes: Vec<u8>, limit: usize) -> Vec<Option<Raster>> {
    // A failed render leaves metadata usable, including the order and number of pages.
    std::panic::catch_unwind(|| {
        let Ok(pdf) = Pdf::new(bytes) else {
            return Vec::new();
        };
        let cache = RenderCache::new();
        pdf.pages()
            .iter()
            .take(limit)
            .map(|page| rasterize(page, &cache, 192))
            .collect()
    })
    .unwrap_or_default()
}

pub fn render_page(path: &Path, page_number: usize, max_edge: u16) -> Result<Raster, String> {
    let bytes = crate::pdf_ops::read_input(path)?;
    std::panic::catch_unwind(|| {
        let pdf = Pdf::new(bytes).map_err(|e| format!("PDF tidak dapat dirender: {e:?}"))?;
        let page = page_number
            .checked_sub(1)
            .and_then(|index| pdf.pages().iter().nth(index))
            .ok_or("Nomor halaman di luar jangkauan.")?;
        rasterize(page, &RenderCache::new(), max_edge)
            .ok_or_else(|| "Dimensi halaman tidak valid.".to_owned())
    })
    .unwrap_or_else(|_| Err("Gagal merender halaman PDF.".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_original_nonblank_page() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("source.pdf");
        crate::pdf_ops::create_sample_pdf(&file, 2, "Thumbnail").unwrap();

        let page = render_page(&file, 2, 192).unwrap();
        assert!(page.width > 0 && page.height <= 192);
        assert!(page.rgba.chunks_exact(4).any(|pixel| pixel[0] < 200));
        assert!(render_page(&file, 3, 192).is_err());
        assert_eq!(thumbnails(std::fs::read(file).unwrap(), 1).len(), 1);
    }
}
