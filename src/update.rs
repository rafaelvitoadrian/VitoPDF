use eframe::egui;
use semver::Version;
use std::{io::Read, sync::mpsc, time::Duration};

const API: &str = "https://api.github.com/repos/rafaelvitoadrian/VitoPDF/releases/latest";
const RELEASE: &str = "https://github.com/rafaelvitoadrian/VitoPDF/releases/latest";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
type Check = Result<Option<Version>, &'static str>;

fn compare(body: &[u8], current: &str) -> Check {
    let invalid = "Versi rilis GitHub tidak dikenali.";
    let json: serde_json::Value = serde_json::from_slice(body).map_err(|_| invalid)?;
    let tag = json["tag_name"].as_str().ok_or(invalid)?;
    let latest = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| invalid)?;
    let current = Version::parse(current).map_err(|_| invalid)?;
    Ok((latest.pre.is_empty() && latest.cmp_precedence(&current).is_gt()).then_some(latest))
}

fn fetch() -> Check {
    let offline = "Tidak bisa menghubungi GitHub. Periksa koneksi lalu coba lagi.";
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(concat!("VitoPDF/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| offline)?;
    let response = client.get(API).send().map_err(|_| offline)?;
    match response.status().as_u16() {
        200 => (),
        404 => return Err("Belum ada rilis publik yang dapat diakses."),
        403 | 429 => return Err("GitHub membatasi permintaan. Coba lagi nanti."),
        _ => return Err("GitHub tidak dapat memuat rilis. Coba lagi nanti."),
    }
    let mut body = Vec::new();
    response
        .take(1024 * 1024)
        .read_to_end(&mut body)
        .map_err(|_| offline)?;
    compare(&body, CURRENT)
}

#[derive(Default)]
pub struct Updates {
    pending: Option<mpsc::Receiver<Check>>,
    result: Option<Check>,
    open: bool,
}

impl Updates {
    fn start(&mut self, ctx: egui::Context) {
        if self.pending.is_some() {
            return;
        }
        self.result = None;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(fetch());
            ctx.request_repaint();
        });
    }

    pub fn button(&mut self, ui: &mut egui::Ui) {
        if ui
            .button("Update")
            .on_hover_text("Cek rilis VitoPDF di GitHub")
            .clicked()
        {
            self.open = true;
            self.start(ui.ctx().clone());
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(check) => self.result = Some(check),
                Err(mpsc::TryRecvError::Empty) => (),
                Err(_) => self.result = Some(Err("Pemeriksaan terhenti. Coba lagi.")),
            }
            if self.result.is_some() {
                self.pending = None;
            }
        }
        let mut open = self.open;
        egui::Window::new("Pembaruan VitoPDF")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(280.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("Versi terpasang  {CURRENT}"));
                match &self.result {
                    None => {
                        ui.label("Memeriksa rilis di GitHub…");
                    }
                    Some(Ok(None)) => {
                        ui.strong("VitoPDF sudah versi terbaru.");
                    }
                    Some(Ok(Some(v))) => {
                        ui.strong(format!("Versi {v} tersedia."));
                        ui.hyperlink_to("Unduh dari GitHub Releases", RELEASE);
                    }
                    Some(Err(msg)) => {
                        ui.label(*msg);
                        if ui.button("Coba lagi").clicked() {
                            self.start(ctx.clone());
                        }
                        ui.hyperlink_to("Buka GitHub Releases", RELEASE);
                    }
                }
            });
        self.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_tags_only() {
        for (tag, newer) in [
            ("v0.10.0", true),
            ("0.9.0", false),
            ("v0.9.0+ci", false),
            ("0.8.0", false),
            ("v1.0.0-beta", false),
        ] {
            let data = serde_json::json!({"tag_name":tag}).to_string();
            assert_eq!(compare(data.as_bytes(), "0.9.0").unwrap().is_some(), newer);
        }
        assert!(compare(b"{}", "0.9.0").is_err());
    }
    #[test]
    #[ignore = "needs access to GitHub"]
    fn live_repository() {
        fetch().unwrap();
    }
}
