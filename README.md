# DompetWASM

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![WebAssembly](https://img.shields.io/badge/WebAssembly-wasm32-654FF0?logo=webassembly)](https://webassembly.org/)
[![Precision](https://img.shields.io/badge/Precision-rust__decimal-10b981)](https://crates.io/crates/rust_decimal)
[![Excel Export](https://img.shields.io/badge/Export-.xlsx%204%20Sheets-217346)](https://crates.io/crates/rust_xlsxwriter)
[![100% Static](https://img.shields.io/badge/Architecture-100%25%20Client--Side-38bdf8)](#privasi--keamanan)
[![License: MIT](https://img.shields.io/badge/License-MIT-slate.svg)](./LICENSE)

Aplikasi web manajemen keuangan pribadi **100% statis** (*client-side*, tanpa backend atau database server) dengan inti mesin finansial **Rust (WebAssembly)** dan antarmuka web modern berbahasa Indonesia. Menggabungkan konsep terbaik dari **YNAB**, **PocketGuard**, **Monarch Money**, **Rocket Money**, dan **Money Lover**.

---

## Ringkasan Fitur

| Modul | Inspirasi | Kemampuan Utama |
|---|---|---|
| **Dashboard Ringkasan** | PocketGuard & Monarch Money | **Safe-to-Spend** (`Saldo Likuid - Tagihan Belum Dibayar - Sisa Budget Wajib - Target Tabungan Bulan Ini`), **Batas Aman Harian**, **Net Worth** (`Aset + Piutang - Utang`), grafik tren 6 bulan & donat pengeluaran per kategori |
| **Transaksi & Multi-Dompet** | Money Lover | Multi-dompet (*Tunai*, *Bank*, *E-Wallet*, *Tabungan/Investasi*), CRUD `Pemasukan`, `Pengeluaran`, `Transfer` dengan pembaruan saldo otomatis, serta filter tanggal, tipe, kategori, dompet & pencarian catatan |
| **Zero-Based Budgeting** | YNAB | Batas anggaran bulanan per kategori, indikator otomatis (`Aman`, `Hampir Habis >= 80%`, `Overspent > 100%`), *rollover* sisa budget ke bulan berikutnya, dan kalkulasi batas pengeluaran harian |
| **Tagihan Rutin & Utang** | Rocket Money & Debt Tracker | Pengingat jatuh tempo tagihan rutin dengan tombol **Bayar Sekarang** (otomatis catat transaksi & majukan jadwal), serta pencatatan **Utang & Piutang** per orang dengan cicilan bertahap dan status otomatis **Lunas** saat sisa `Rp 0` |
| **Target Tabungan** | Goal Buckets | Target nominal, target bulanan, tenggat waktu, dompet tertaut, dan alokasi dana instan |
| **Backup, Restore & Excel** | Native Client-Side | Unduh cadangan penuh JSON (`backup-keuangan-YYYY-MM-DD.json`), pulihkan dengan mode **Timpa Data** atau **Gabungkan**, serta ekspor laporan Excel asli (`.xlsx`) 4 sheet via `rust_xlsxwriter` |

---

## Arsitektur & Struktur Proyek

```text
dompet-keuangan-wasm/
├── Cargo.toml            # Manifest crate Rust (rust_decimal, chrono, rust_xlsxwriter, wasm-bindgen)
├── build.ps1             # Script build & verifikasi lengkap
├── src/
│   ├── models.rs         # Struct, enum domain, error terstruktur, dan DTO serialisasi
│   ├── engine.rs         # Logika bisnis inti (Safe-to-Spend, Net Worth, YNAB, tagihan, utang, demo data)
│   ├── persistence.rs    # Auto-sync localStorage, JSON Backup/Restore, generator .xlsx 4 sheet
│   └── lib.rs            # Antarmuka wasm-bindgen (FinanceApp)
└── ui/                   # Direktori statis siap-deploy (Root Directory di Vercel)
    ├── index.html
    ├── styles.css        # Tema responsif (Dark Mode default + Light Mode toggle)
    ├── format.js         # Formatter Rupiah berbasis string (bebas floating-point drift)
    ├── charts.js         # Grafik SVG responsif tanpa dependensi CDN eksternal
    ├── app.js            # Pengendali UI & integrasi modul WASM
    └── pkg/              # Hasil kompilasi WebAssembly (dompet_wasm.js & dompet_wasm_bg.wasm)
```

---

## Deploy ke Vercel (Gratis & 100% Statis)

Karena hasil kompilasi WebAssembly sudah tersedia di `ui/pkg/`, Anda dapat langsung men-deploy repo ini ke **Vercel** tanpa memerlukan toolchain Rust di server build:

1. Buka [Vercel Dashboard](https://vercel.com/new) dan impor repository GitHub **`dompet-keuangan-wasm`**.
2. Pada bagian **Configure Project**, atur:
   - **Framework Preset**: `Other`
   - **Root Directory**: `ui`
   - **Build Command**: *(kosongkan / Override off)*
   - **Output Directory**: *(biarkan default `.`)*
3. Klik **Deploy**.

---

## Menjalankan & Build Lokal

### Menjalankan Tanpa Build Ulang
```powershell
python -m http.server 8080 --directory ui
```
Buka `http://localhost:8080` di browser, lalu klik **"Muat Data Contoh"** untuk mencoba seluruh fitur secara instan.

### Build Ulang WebAssembly (Opsional)
Prasyarat: `rustup` dengan target `wasm32-unknown-unknown` dan `wasm-pack`.

```powershell
# Pemeriksaan lint target WebAssembly
cargo clippy --target wasm32-unknown-unknown -- -D warnings

# Build paket WASM rilis ke ui/pkg
wasm-pack build --target web --release --out-dir ui/pkg
```

---

## Privasi & Keamanan

- **100% Lokal di Browser**: Seluruh transaksi, saldo dompet, anggaran, dan catatan utang disimpan langsung di `localStorage` browser perangkat Anda. Tidak ada server, API eksternal, atau telemetri.
- **Presisi Keuangan**: Seluruh nominal uang dihitung menggunakan `rust_decimal` (desimal eksak) di Rust WebAssembly sehingga terbebas dari *floating-point rounding error*.

## Lisensi

Dirilis di bawah lisensi [MIT](./LICENSE).
