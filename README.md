# VitoPDF

Studio PDF desktop **100% offline** yang dibangun dengan **Rust** (`eframe` / `egui` + `lopdf`), dikemas menjadi satu file eksekusi tunggal (`vitopdf.exe`) tanpa instalasi dan tanpa koneksi internet.

Seluruh pemrosesan dilakukan secara lokal di perangkat Anda. File sumber tidak pernah dimodifikasi; setiap hasil disimpan secara atomik ke satu folder terkelola (`vitopdf_output/`) dengan batas aman **5 MB per file**.

---

## Tampilan Aplikasi

### Beranda (Mode Terang & Mode Gelap)

![Beranda VitoPDF Mode Terang](docs/screenshots/beranda-light.png)

![Beranda VitoPDF Mode Gelap](docs/screenshots/beranda-dark.png)

### Workspace Alat & Pratinjau Langsung

Lihat cuplikan teks dan simulasi urutan, rotasi, penomoran, atau watermark sebelum menyimpan. Batas 5 MB berlaku untuk setiap file masukan dan keluaran.

![Workspace Gabung PDF dan Pratinjau Langsung](docs/screenshots/workspace-gabung.png)

### Folder Output Terkelola

Semua hasil proses disimpan di satu folder `vitopdf_output/` dengan fitur buka langsung, buka di Explorer, hapus satuan, dan hapus semua (konfirmasi 2 langkah).

![Halaman Folder Output VitoPDF](docs/screenshots/folder-output.png)

---

## 12 Alat PDF Offline

| # | Alat | Tag | Fungsi |
|---|---|---|---|
| 1 | **Gabung PDF** | `MERGE` | Menggabungkan beberapa file PDF secara berurutan dengan pratinjau langsung. |
| 2 | **Pisah PDF** | `SPLIT` | Memisahkan satu PDF menurut rentang halaman, setiap N halaman, atau per halaman. |
| 3 | **Kompres PDF** | `OPT` | Mengompres stream (`FlateDecode`) dan membersihkan objek tak terpakai secara lossless. |
| 4 | **Hapus Halaman** | `DEL` | Menghapus halaman pilihan lewat input rentang atau klik langsung di pratinjau. |
| 5 | **Ekstrak Halaman** | `EXT` | Mengambil halaman tertentu menjadi dokumen PDF baru. |
| 6 | **Atur Urutan** | `SORT` | Menyusun ulang urutan halaman secara bebas atau membalik urutan seluruh dokumen. |
| 7 | **Putar PDF** | `ROT` | Memutar seluruh atau sebagian halaman 90°, 180°, atau 270°. |
| 8 | **Nomor Halaman** | `123` | Menambahkan nomor halaman otomatis dengan posisi, margin, ukuran font, dan format kustom. |
| 9 | **Watermark Teks** | `WM` | Menambahkan stempel teks transparan diagonal, horizontal, header, atau footer. |
| 10 | **Gambar ke PDF** | `IMG` | Mengonversi gambar JPG, PNG, BMP, atau WebP menjadi satu file PDF. |
| 11 | **Buka Password** | `KEY` | Menghapus proteksi password dari PDF terkunci secara lokal (dengan kata sandi yang valid). |
| 12 | **Info & Metadata** | `INFO` | Menampilkan detail teknis PDF serta mengubah Judul, Penulis, Subjek, Kata Kunci, dan Pembuat. |

---

## Keamanan & Arsitektur

- **100% Offline**: Tidak ada panggilan jaringan, telemetri, atau unggahan dokumen ke server eksternal.
- **File Asli Tidak Diubah**: Semua operasi membaca file sumber sebagai *read-only* dan menulis file baru ke `vitopdf_output/`.
- **Penyimpanan Atomik**: Output ditulis terlebih dahulu ke file sementara (`.vito.tmp`), diverifikasi header `%PDF-` dan ukurannya, lalu dipindahkan ke nama final untuk mencegah file korup.
- **Batas 5 MB per File**: Validasi ukuran diterapkan pada input maupun output untuk menjaga proses tetap ringan dan responsif.
- **Dukungan Argumen CLI**: Anda dapat membuka file atau mode tertentu langsung lewat command line, misalnya:
  ```powershell
  vitopdf.exe --dark
  vitopdf.exe --output
  vitopdf.exe --tool merge dokumen1.pdf dokumen2.pdf
  ```

---

## Unduh (Windows Single-EXE)

Unduh file `vitopdf-windows-x64.exe` terbaru langsung dari halaman **[GitHub Releases](https://github.com/rafaelvitoadrian/VitoPDF/releases/latest)**, lalu jalankan tanpa perlu instalasi.

---

## Build dari Source

### Prasyarat
- [Rust Toolchain](https://rustup.rs/) (edition 2024, lihat [rust-toolchain.toml](rust-toolchain.toml))

### Perintah Pengembangan

```bash
# Jalankan pengujian unit
cargo test

# Jalankan aplikasi dalam mode pengembangan
cargo run

# Build single-exe release yang teroptimasi
cargo build --release
```

File binary hasil build berada di `target/release/vitopdf.exe`.

---

## Membuat Rilis Baru di GitHub

Repositori ini dilengkapi GitHub Actions untuk CI dan pembuatan Release otomatis:

- **CI** ([.github/workflows/ci.yml](.github/workflows/ci.yml)): berjalan otomatis pada setiap `push` dan `pull_request` ke `main` untuk mengecek format, `clippy`, `cargo test`, dan build release.
- **Release** ([.github/workflows/release.yml](.github/workflows/release.yml)): berjalan otomatis saat Anda mendorong tag versi `v*` (atau dijalankan manual lewat tab *Actions*):

```bash
git tag v0.1.0
git push origin v0.1.0
```

Workflow akan membangun `vitopdf-windows-x64.exe`, membuat checksum `SHA256SUMS.txt`, dan mempublikasikan halaman **GitHub Release** secara otomatis.
