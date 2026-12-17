#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cli;
mod edit_session;
mod editor;
mod pdf_ops;
mod palette;
mod preview;
mod reader;
mod settings;
mod update;
mod workbench;

use eframe::egui;

fn create_app_icon() -> egui::IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let dx = if x < 5 {
                5 - x
            } else if x >= size - 5 {
                x - (size - 6)
            } else {
                0
            };
            let dy = if y < 5 {
                5 - y
            } else if y >= size - 5 {
                y - (size - 6)
            } else {
                0
            };
            let inside_rounded = dx * dx + dy * dy <= 25;
            if !inside_rounded {
                continue;
            }

            let in_doc = (9..=22).contains(&x) && (6..=25).contains(&y);
            let in_fold = x >= 18 && y <= 10 && (x - 18) + (10 - y) > 4;
            let is_line = (12..=19).contains(&x) && (y == 14 || y == 18 || y == 22);

            if in_doc && !in_fold && !is_line {
                rgba[idx] = 255;
                rgba[idx + 1] = 255;
                rgba[idx + 2] = 255;
                rgba[idx + 3] = 255;
            } else {
                rgba[idx] = 229;
                rgba[idx + 1] = 50;
                rgba[idx + 2] = 45;
                rgba[idx + 3] = 255;
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn main() -> eframe::Result<()> {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|arg| arg == "--cli") {
        #[cfg(windows)]
        cli::attach_console();
        match cli::run(args.collect()) {
            Ok(message) => println!("{message}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("VitoPDF: Studio PDF Offline")
            .with_inner_size([1200.0, 780.0])
            .with_min_inner_size([340.0, 420.0])
            .with_icon(create_app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "VitoPDF",
        options,
        Box::new(|cc| Ok(Box::new(app::VitoPdfApp::new(cc)))),
    )
}
