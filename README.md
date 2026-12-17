# VitoPDF

Studio PDF desktop dengan **pemrosesan PDF offline** yang dibangun dengan **Rust** (`eframe` / `egui` + `lopdf`), dikemas menjadi satu file eksekusi tunggal (`vitopdf.exe`) tanpa instalasi.

Tombol **Update** hanya menghubungi [GitHub Releases VitoPDF](https://github.com/rafaelvitoadrian/VitoPDF/releases/latest) saat diklik. Aplikasi membandingkan versi stabil dengan versi terpasang dan menyediakan tautan unduh jika tersedia. Di Windows x64, pilih **Unduh dan pasang** untuk mengunduh EXE dan mencocokkan SHA-256 dengan `SHA256SUMS.txt` dari rilis yang sama. Simpan pekerjaan lalu buka ulang aplikasi. Pemeriksaan ini memvalidasi integritas unduhan. Dokumen tidak dikirim.

Seluruh pemrosesan dilakukan secara lokal di perangkat Anda. File sumber tidak pernah dimodifikasi; setiap hasil disimpan secara atomik ke folder hasil yang dapat dipilih (bawaan `vitopdf_output/`) dengan batas masukan **256 MiB per file**. Hasil boleh melebihi ukuran tersebut.

---

## Tampilan Aplikasi

### Beranda (Mode Terang & Mode Gelap)

![Beranda VitoPDF Mode Terang](docs/screenshots/beranda-light.png)

![Beranda VitoPDF Mode Gelap](docs/screenshots/beranda-dark.png)

### Mode Edit PDF

Klik **Buka PDF** (Ctrl+O) atau seret PDF ke beranda. Gunakan **Ctrl+K** untuk mencari perintah di beranda, ruang alat, atau editor. Daftar terakhir dibuka hanya tersimpan selama sesi berjalan.

Di editor, gunakan **Buka PDF → Buka di tab baru…** untuk membuka dokumen lain dan klik nama file pada bilah tab untuk berpindah. **Baca** menyembunyikan panel samping. Klik **Semua alat** untuk menampilkan kembali alat. Alat ada di kiri, halaman asli di tengah, dan properti di kanan. Di jendela sempit, panel alat dan properti bisa dilipat.

- **Tampilan** menyediakan satu halaman, dua halaman, dan gulir berkelanjutan. Klik halaman untuk kembali mengedit. Di panel **Halaman**, seret thumbnail ke posisi tujuan.
- **Ekspor PDF** menyimpan dokumen ke DOCX, XLSX (satu lembar per halaman), atau halaman aktif ke PNG. Excel memisahkan kolom berdasarkan posisi teks. Hasil bisa berbeda dari tata letak asli.
- **Anotasi** menyorot, menggarisbawahi, mencoret frasa, atau menambahkan goresan bebas. Klik **Terapkan** setelah menggambar.
- **Redaksi** menghapus semua kecocokan teks pada PDF tanpa tanda tangan digital. Simpan sebagai salinan dan periksa hasilnya. Periksa terpisah gambar, bookmark, komentar, dan lampiran yang mungkin memuat informasi sensitif.
- **Cari teks** (Ctrl+F) menyorot kecocokan dan menampilkan hingga 200 hasil. **Bookmark** menandai halaman dan menavigasi dokumen.
- **Pindai & OCR** mengenali teks pada halaman pemindaian jika model OCR tertanam. **Lindungi PDF** menetapkan kata sandi sebelum menyimpan salinan.
- **Tanda tangan** dapat berupa gambar atau goresan tangan untuk penanda visual. Untuk tanda tangan digital, gunakan sertifikat PKCS#12 lokal untuk menyimpan salinan bertanda tangan. Dokumen kerja tetap terbuka.
- **Edit teks** memilih paragraf dari halaman atau daftar. **Tambah teks** menempatkan teks baru pada titik yang dipilih.
- **Komentar** menambah atau menghapus catatan. **Isi formulir** mengubah nilai field interaktif yang dapat diedit.
- **Atur halaman** memutar, menggeser, menduplikasi, menghapus, atau menyisipkan halaman kosong maupun halaman dari PDF lain. Gunakan **Urungkan** dan **Ulangi** untuk meninjau perubahan.

![Mode Edit PDF dengan alat, halaman, dan properti](docs/screenshots/edit-pdf.png)

<details>
<summary>Tampilan editor di jendela sempit</summary>

![Mode Edit PDF pada lebar 412 piksel](docs/screenshots/edit-pdf-compact.png)

</details>

### Workspace Alat & Pratinjau Langsung

Lihat thumbnail halaman asli serta simulasi urutan, rotasi, penomoran, dan watermark. Pilih **Buka pembaca PDF** untuk melihat halaman lain, memperbesar, mencari teks, dan melompat lewat bookmark. Aplikasi membaca dokumen dan merender thumbnail di latar belakang.

![Workspace Gabung PDF dan Pratinjau Langsung](docs/screenshots/workspace-gabung.png)

### Folder Output Terkelola

**Simpan salinan** membuat nama unik di folder hasil. **Simpan sebagai…** menentukan nama dan lokasi untuk satu file. Untuk mengganti lokasi bawaan, buka **Hasil → Atur folder…** dari beranda atau **Folder hasil** dari editor. Pengaturan tersimpan di `vitopdf-settings.json` di sebelah EXE ketika diubah. Folder di bawah direktori EXE disimpan sebagai path relatif agar tetap bisa dipindahkan bersama aplikasi.

Aksi hapus di daftar hasil tersedia untuk folder bawaan. Folder pilihan dapat dibuka untuk meninjau file yang sudah ada.

![Folder dan pengaturan hasil](docs/screenshots/folder-output.png)

---

## Penggunaan sumber daya saat idle

Diukur pada build rilis `v0.3.0` di Linux x64 dengan Xvfb dan renderer perangkat lunak, pada ukuran jendela 1200 × 780. Pengukuran berlangsung 20 detik setelah tampilan stabil. RAM adalah median RSS proses dari 20 sampel, dan CPU adalah rata-rata relatif terhadap satu inti logis.

| Kondisi idle | RAM | CPU |
|---|---:|---:|
| Beranda tanpa dokumen | 94,1 MiB | 0,00% |
| Edit PDF dengan PDF dua halaman terbuka | 115,6 MiB | 0,05% |

Pengukuran dilakukan tanpa menjalankan OCR. Editor merender satu halaman per permintaan dan menjalankan pekerjaan PDF di latar belakang.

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
- **File Asli Tidak Diubah**: Semua operasi membaca file sumber sebagai *read-only* dan menulis salinan baru ke folder hasil atau lokasi pilihan.
- **Penyimpanan Atomik**: Hasil ditulis ke file sementara di folder tujuan dan dipublikasikan tanpa menimpa file yang sudah ada. Hasil gabung dan pisah dibuka ulang untuk memeriksa jumlah halaman.
- **Keutuhan dokumen**. Gabung membawa bookmark, field formulir, lampiran tingkat dokumen, serta tujuan tautan internal. Pisah mempertahankan bookmark untuk halaman yang ikut disalin.
- **Batas masukan 256 MiB**. Batas ini menjaga penggunaan memori saat membuka dokumen. Hasil dapat lebih besar. File yang akan dibuka kembali sebagai masukan tetap mengikuti batas masukan.

## OCR dan alat dokumen

Di panel **Pratinjau**, buka **Alat dokumen**, pilih file, lalu pilih **Buat PDF yang bisa dicari (OCR)**. EXE rilis sudah menyertakan model OCR untuk teks Latin. Dokumen asli tetap disimpan terpisah.

**Jalankan skrip PDF** menerima prosedur JSON untuk menyisipkan halaman, membatalkan dan mengulangi perubahan, mengisi formulir, menambah komentar, meredaksi isi, menerapkan password dan izin, serta menandatangani dokumen dengan identitas digital. Aplikasi menyimpan hasilnya di folder hasil yang dikonfigurasi.

Contoh prosedur yang menyisipkan satu halaman kosong sebagai halaman kedua.

```json
{
  "steps": [
    {"tool": "page_insert_blank", "args": {"at": 2}}
  ]
}
```

## CLI dari EXE yang sama

```powershell
.\vitopdf-windows-x64.exe --edit laporan.pdf
.\vitopdf-windows-x64.exe --cli info laporan.pdf
.\vitopdf-windows-x64.exe --cli merge gabungan.pdf laporan.pdf lampiran.pdf
.\vitopdf-windows-x64.exe --cli render laporan.pdf halaman-1.png 1
.\vitopdf-windows-x64.exe --cli ocr hasil-scan.pdf bisa-dicari.pdf
.\vitopdf-windows-x64.exe --cli tools
.\vitopdf-windows-x64.exe --cli workbench laporan.pdf hasil.pdf prosedur.json
```

`--cli tools` menampilkan skema argumen untuk setiap langkah. Mode workbench menetapkan ID dokumen secara otomatis. Untuk membuka dokumen terenkripsi, simpan password sebagai properti `password` tingkat atas pada skrip. CLI menolak tujuan yang sudah ada. Untuk menunggu proses EXE GUI dari skrip PowerShell, gunakan `Start-Process -Wait -PassThru`.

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

# Untuk menyertakan OCR pada build lokal (PowerShell)
$env:VITOPDF_OCR_MODELS = Join-Path $PWD "target/ocr-models"
python scripts/fetch-ocr-models.py $env:VITOPDF_OCR_MODELS
cargo test --locked

# Build single-exe release yang teroptimasi
cargo build --release
```

File binary hasil build berada di `target/release/vitopdf.exe`.

---

## Membuat Rilis Baru di GitHub

GitHub Actions menjalankan uji unit di Windows dan validasi independen qpdf di Linux. Rilis Windows menyertakan model OCR di dalam EXE, lalu menguji EXE itu dari folder yang bersih.

- **CI** ([.github/workflows/ci.yml](.github/workflows/ci.yml)) berjalan saat push dan pull request ke `main`.
- **Release** ([.github/workflows/release.yml](.github/workflows/release.yml)): berjalan otomatis saat Anda mendorong tag versi `v*` (atau dijalankan manual lewat tab *Actions*):

```bash
git tag v0.4.0
git push origin v0.4.0
```

Workflow akan membangun `vitopdf-windows-x64.exe`, membuat checksum `SHA256SUMS.txt`, dan mempublikasikan halaman **GitHub Release** secara otomatis.

Lisensi komponen tertanam tersedia di [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) dan melalui `--cli licenses`.
