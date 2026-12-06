use crate::{pdf_ops, preview};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

const HELP: &str = "VitoPDF --cli <perintah>
  info <input.pdf>
  merge <output.pdf> <input1.pdf> <input2.pdf> ...
  split <input.pdf> <output-folder> <ranges|every:N|each>
  extract <input.pdf> <output.pdf> <pages>
  remove <input.pdf> <output.pdf> <pages>
  rotate <input.pdf> <output.pdf> <90|180|270> [pages]
  compress <input.pdf> <output.pdf>
  render <input.pdf> <output.png> <page>
  search <input.pdf> <text>
  tools
  workbench <input.pdf> <output.pdf> <procedure.json>
  ocr <input.pdf> <output.pdf>
  licenses
Spesifikasi halaman: 1,3,5-8 atau 4-end.";

pub fn run(command: Vec<OsString>) -> Result<String, String> {
    let args: Vec<&Path> = command.iter().map(Path::new).collect();
    let arg = |index: usize| {
        args[index]
            .to_str()
            .ok_or_else(|| "Argumen teks harus menggunakan Unicode.".to_owned())
    };
    let page = |index: usize| {
        arg(index)?
            .parse::<usize>()
            .map_err(|_| "Nomor halaman tidak valid.".to_owned())
    };

    match args.first().and_then(|path| path.to_str()) {
        None | Some("help" | "--help") => Ok(HELP.to_owned()),
        Some("licenses") if args.len() == 1 => {
            Ok(include_str!("../THIRD-PARTY-NOTICES.txt").to_owned())
        }
        Some("tools") if args.len() == 1 => crate::workbench::catalogue(),
        Some("workbench") if args.len() == 4 => {
            let recipe = pdf_ops::read_input(args[3])?;
            let recipe = serde_json::from_slice(&recipe)
                .map_err(|e| format!("Skrip JSON tidak valid: {e}"))?;
            crate::workbench::run(args[1], args[2], recipe)
        }
        Some("ocr") if args.len() == 3 => crate::workbench::ocr(args[1], args[2]),
        Some("info") if args.len() == 2 => {
            let info = pdf_ops::get_pdf_info(args[1])?;
            Ok(format!(
                "PDF {} · {} halaman · {}\n{}",
                info.version,
                info.page_count,
                pdf_ops::format_bytes(info.file_size),
                info.metadata.title,
            ))
        }
        Some("merge") if args.len() >= 4 => {
            let inputs: Vec<PathBuf> = args[2..].iter().copied().map(Path::to_path_buf).collect();
            pdf_ops::merge_pdfs(&inputs, args[1])
        }
        Some("split") if args.len() == 4 => {
            let spec = arg(3)?;
            let mode = if spec == "each" {
                pdf_ops::SplitMode::EveryPage
            } else if let Some(count) = spec.strip_prefix("every:") {
                pdf_ops::SplitMode::EveryNPages(
                    count.parse().map_err(|_| "Jumlah halaman tidak valid.")?,
                )
            } else {
                pdf_ops::SplitMode::ByRanges(spec.to_owned())
            };
            pdf_ops::split_pdf(args[1], &mode, args[2]).map(|(_, message)| message)
        }
        Some("extract") if args.len() == 4 => {
            pdf_ops::extract_or_reorder_pages(args[1], arg(3)?, args[2])
        }
        Some("remove") if args.len() == 4 => pdf_ops::remove_pages(args[1], arg(3)?, args[2]),
        Some("rotate") if matches!(args.len(), 4 | 5) => {
            let angle = arg(3)?.parse().map_err(|_| "Sudut rotasi tidak valid.")?;
            let pages = if args.len() == 5 { Some(arg(4)?) } else { None };
            pdf_ops::rotate_pdf(args[1], angle, pages, args[2])
        }
        Some("compress") if args.len() == 3 => {
            let report = pdf_ops::compress_pdf(args[1], args[2])?;
            Ok(format!(
                "{} → {}",
                pdf_ops::format_bytes(report.original_bytes),
                pdf_ops::format_bytes(report.compressed_bytes)
            ))
        }
        Some("render") if args.len() == 4 => {
            let raster = preview::render_page(args[1], page(3)?, 1600)?;
            let mut png = Vec::new();
            use image::ImageEncoder;
            image::codecs::png::PngEncoder::new(&mut png)
                .write_image(
                    &raster.rgba,
                    u32::from(raster.width),
                    u32::from(raster.height),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|e| e.to_string())?;
            let output_dir = args[2]
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let mut temp =
                tempfile::NamedTempFile::new_in(output_dir).map_err(|e| e.to_string())?;
            temp.write_all(&png).map_err(|e| e.to_string())?;
            temp.persist_noclobber(args[2]).map_err(|e| e.to_string())?;
            Ok(args[2].display().to_string())
        }
        Some("search") if args.len() == 3 => {
            let pages = pdf_ops::search_pages(args[1], arg(2)?)?;
            Ok(pages
                .into_iter()
                .map(|(page, snippet)| format!("{page}\t{snippet}"))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        _ => Err(format!("Perintah atau jumlah argumen tidak valid.\n{HELP}")),
    }
}

#[cfg(windows)]
pub fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(kind: u32) -> *mut std::ffi::c_void;
        fn SetStdHandle(kind: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    // A GUI executable has no console when double-clicked. The CLI can reuse the
    // invoking shell while keeping any existing pipe or file redirections.
    const OUTPUT: u32 = -11_i32 as u32;
    const ERROR: u32 = -12_i32 as u32;
    unsafe {
        let stdout = GetStdHandle(OUTPUT);
        let stderr = GetStdHandle(ERROR);
        if AttachConsole(u32::MAX) != 0 {
            for (kind, handle) in [(OUTPUT, stdout), (ERROR, stderr)] {
                if !handle.is_null() && handle as isize != -1 {
                    SetStdHandle(kind, handle);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_renders_and_searches_fixture() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.pdf");
        let output = temp.path().join("page.png");
        pdf_ops::create_sample_pdf(&source, 2, "Cari saya").unwrap();
        let search = run(vec![
            "search".into(),
            source.as_os_str().into(),
            "cari saya".into(),
        ])
        .unwrap();
        assert_eq!(search.lines().count(), 2);
        let render = vec![
            "render".into(),
            source.into_os_string(),
            output.as_os_str().into(),
            "2".into(),
        ];
        run(render.clone()).unwrap();
        assert!(image::open(output).is_ok());
        assert!(
            run(render).is_err(),
            "CLI must not overwrite a rendered image"
        );
    }
}
