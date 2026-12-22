# StopCharge ASUS

![License: MIT](https://img.shields.io/badge/License-MIT-0EA5E9.svg)
![Platform: Windows](https://img.shields.io/badge/Platform-Windows%2010%2F11-1E293B.svg)
![Built with Rust](https://img.shields.io/badge/Built%20with-Rust%20%2B%20Win32-F97316.svg)

Aplikasi **GUI tunggal (`StopCharge.exe`)** berbasis **pure Rust + Win32 API** (tanpa dependensi eksternal) untuk mengatur batas pengisian daya baterai laptop ASUS langsung di level hardware (`\\.\ATKACPI`), memantau kesehatan baterai, mencatat riwayat harian, dan memandu kalibrasi baterai 4 langkah — **by compastiangroup**.

## Preview Aplikasi

| Kontrol Baterai | Riwayat & Kalibrasi |
| :---: | :---: |
| ![Preview Kontrol Baterai](assets/preview-control.png) | ![Preview Riwayat & Kalibrasi](assets/preview-history.png) |

## Fitur Utama
- **Batas Cas Hysteresis (Stop & Mulai Cas Ulang)**
  - Atur **Stop Charge** (`60%–100%`, misalnya `85%` atau `90%`) dan **Start Charge** (`20%–95%`, default `50%`).
  - Saat baterai mencapai batas stop, cas dihentikan via EC (`DEVS 0x00120057`) dan tetap ditahan sampai baterai turun **di bawah** batas mulai cas, lalu mengisi kembali otomatis.
  - Status `holding_stop` tersimpan di `%APPDATA%\StopCharge\config.ini`, jadi tetap ingat walau laptop di-restart.
- **Informasi & Kesehatan Baterai Real-Time**
  - Membaca langsung dari Windows Battery Class Driver (`IOCTL_BATTERY_QUERY_INFORMATION` & `IOCTL_BATTERY_QUERY_STATUS`) tanpa perlu Run as Administrator.
  - Menampilkan persentase, daya real-time (Watt), tegangan (V), kapasitas saat ini vs kapasitas penuh (Wh), kapasitas desain (baru), tingkat aus (Wear Level), dan tipe baterai.
- **Tab `Riwayat & Kalibrasi`**
  - **Riwayat Kesehatan Baterai:** otomatis mencatat snapshot harian ke `%APPDATA%\StopCharge\health_history.csv` (lengkap dengan tombol *Catat Sekarang* & *Buka File CSV*).
  - **Tabel Kalibrasi 4 Langkah:** memandu siklus kalibrasi (`100%` → tahan `15–30 menit` → pakai `≤ 15%` → isi ulang `100%`), otomatis melepas batas cas sementara, menyimpan tanggal kalibrasi terakhir, dan mengembalikan batas cas sebelumnya saat selesai.
- **Anti-Konflik MyASUS (`ASUSOptimization`)**
  - Mendeteksi otomatis bila layanan `ASUSOptimization` aktif (yang sering mereset batas cas EC kembali ke `100%`) dan menyediakan tombol **1-klik `Matikan Konflik`**.
- **Persisten & Ringan**
  - Tampilan modern **Dark Mode** dengan ikon kustom tertanam (`assets/app.ico`), ukuran binary ~370 KB.
  - Bersembunyi di **System Tray** saat tombol `[X]` ditutup, serta **Auto-Start Windows** (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) dengan mode `--background`.

## Struktur Proyek
- `src/lib.rs` — Komunikasi ASUS `\\.\ATKACPI`, pembacaan Battery Class Driver, logika hysteresis, riwayat CSV, status kalibrasi, konfigurasi, registry auto-start, dan unit tests.
- `src/main.rs` — GUI Win32 modern (double-buffered dark mode), 2 tab (`Kontrol Baterai` & `Riwayat & Kalibrasi`), dan System Tray daemon.
- `assets/app.ico` & `assets/app.rc` + `build.rs` — Penyematan ikon multi-resolusi ke executable via `windres`.
- `assets/preview-control.png` & `assets/preview-history.png` — Screenshot preview aplikasi.
- `.cargo/config.toml` — Konfigurasi linker self-contained untuk target `x86_64-pc-windows-gnu`.

## Build & Test
```powershell
cargo test --lib
cargo build --release
```
Hasil kompilasi berada di `target\release\StopCharge.exe`.

## Lisensi
Didistribusikan di bawah lisensi **MIT** — lihat file [LICENSE](LICENSE) untuk detail lengkap.

---
*by compastiangroup*
