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

#[cfg(any(windows, test))]
fn verified_download(version: &Version, mut output: impl std::io::Write) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    const FILE: &str = "vitopdf-windows-x64.exe";
    let base = format!("https://github.com/rafaelvitoadrian/VitoPDF/releases/download/v{version}");
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .user_agent("VitoPDF")
        .timeout(Duration::from_secs(240))
        .build()
        .map_err(|e| e.to_string())?;
    let get = |file: &str| {
        client
            .get(format!("{base}/{file}"))
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| "Aset rilis tidak tersedia. Periksa koneksi dan coba lagi.")
    };
    let mut sums = String::new();
    get("SHA256SUMS.txt")?
        .take(8192)
        .read_to_string(&mut sums)
        .map_err(|e| e.to_string())?;
    let expected = sums
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            (parts.next() == Some(FILE)
                && hash.len() == 64
                && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then_some(hash)
        })
        .ok_or("Checksum rilis tidak valid.")?;
    let mut exe = get(FILE)?;
    let mut buf = [0; 65536];
    let mut hash = Sha256::new();
    let mut size = 0;
    loop {
        let n = exe.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        size += n;
        if size > 512 * 1024 * 1024 {
            return Err("Ukuran pembaruan terlalu besar.".into());
        }
        hash.update(&buf[..n]);
        output.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    if size == 0
        || !hash
            .finalize()
            .iter()
            .enumerate()
            .all(|(i, byte)| u8::from_str_radix(&expected[2 * i..2 * i + 2], 16) == Ok(*byte))
    {
        return Err("SHA-256 tidak cocok. Pembaruan dibatalkan.".into());
    }
    Ok(())
}

#[cfg(windows)]
fn install(version: &Version) -> Result<(), String> {
    let mut file = tempfile::Builder::new()
        .suffix(".exe")
        .tempfile()
        .map_err(|e| e.to_string())?;
    verified_download(version, &mut file)?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    let path = file.into_temp_path();
    self_replace::self_replace(&path).map_err(|e| format!("Gagal memasang pembaruan. {e}"))
}

#[derive(Default)]
pub struct Updates {
    pending: Option<mpsc::Receiver<Check>>,
    result: Option<Check>,
    open: bool,
    #[cfg(windows)]
    download: Option<mpsc::Receiver<Result<(), String>>>,
    #[cfg(windows)]
    installed: Option<Result<(), String>>,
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

    pub fn check(&mut self, ctx: &egui::Context) {
        self.open = true;
        #[cfg(windows)]
        if self.download.is_some() || matches!(self.installed, Some(Ok(()))) {
            return;
        }
        self.start(ctx.clone());
    }
    pub fn button(&mut self, ui: &mut egui::Ui) {
        if ui
            .button("Update")
            .on_hover_text("Cek rilis VitoPDF di GitHub")
            .clicked()
        {
            self.check(ui.ctx());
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
        #[cfg(windows)]
        if let Some(rx) = &self.download {
            match rx.try_recv() {
                Ok(result) => {
                    self.installed = Some(result);
                    self.download = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.installed = Some(Err("Unduhan terhenti.".into()));
                    self.download = None;
                }
                Err(mpsc::TryRecvError::Empty) => (),
            }
        }
        #[cfg(windows)]
        if self.download.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.open = true;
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
                        #[cfg(windows)]
                        if self.download.is_some() {
                            ui.label("Mengunduh dan memverifikasi SHA-256…");
                        } else if matches!(self.installed, Some(Ok(()))) {
                            ui.label("Terpasang. Simpan pekerjaan dan buka ulang VitoPDF.");
                        } else {
                            if let Some(Err(error)) = &self.installed {
                                ui.label(error);
                            }
                            if ui.button("Unduh dan pasang").clicked() {
                                let version = v.clone();
                                let ctx = ctx.clone();
                                let (tx, rx) = mpsc::channel();
                                self.download = Some(rx);
                                std::thread::spawn(move || {
                                    let _ = tx.send(install(&version));
                                    ctx.request_repaint();
                                });
                            }
                        }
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
    fn verify_release_asset() {
        let tag = std::env::var("VITO_TEST_VERSION").unwrap_or_else(|_| "0.3.0".into());
        verified_download(&Version::parse(&tag).unwrap(), std::io::sink()).unwrap();
    }
    #[test]
    #[ignore = "needs GitHub"]
    fn live_repository() {
        fetch().unwrap();
    }
}
