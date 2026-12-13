# DompetWASM

Aplikasi web manajemen keuangan pribadi **100% statis** (berjalan penuh di browser tanpa server atau database backend) dengan inti mesin finansial **Rust (WebAssembly)** dan antarmuka modern berbahasa Indonesia.

## Fitur Utama
- **Presisi Keuangan Mutlak**: Seluruh perhitungan memakai `rust_decimal` untuk mencegah galat pembulatan *floating-point*.
- **Manajemen Waktu (`chrono` + `wasmbind`)**: Siklus bulanan, sisa hari efektif, dan jatuh tempo tagihan.
- **Dashboard Ringkasan (PocketGuard & Monarch Money)**:
  - **Safe-to-Spend**: `Total Saldo Likuid - Tagihan Belum Dibayar - Sisa Budget Wajib - Sisa Target Tabungan Bulan Ini` + batas aman belanja harian.
  - **Net Worth**: `Total Aset (Dompet + Piutang) - Total Liabilitas (Utang)`.
  - Grafik SVG tren 6 bulan & donat proporsi pengeluaran per kategori.
- **Transaksi & Multi-Dompet (Money Lover)**: CRUD `Pemasukan`, `Pengeluaran`, `Transfer` dengan pembaruan saldo otomatis, filter tanggal/kategori/dompet, dan pencarian catatan.
- **Zero-Based Budgeting (YNAB)**: Status otomatis (`Aman`, `Hampir Habis >= 80%`, `Overspent > 100%`), dukungan *rollover* ke bulan berikutnya, dan batas belanja harian.
- **Tagihan Berulang & Utang-Piutang (Rocket Money)**: Tombol *Bayar Sekarang*, cicilan utang-piutang parsial, dan status otomatis `Lunas` saat sisa `0`.
- **Target Tabungan**: *Goal buckets* dengan alokasi dana instan.
- **Backup, Restore & Ekspor Excel (`.xlsx`)**:
  - Cadangan penuh JSON (`backup-keuangan-YYYY-MM-DD.json`) dengan opsi **Timpa Data** atau **Gabungkan**.
  - Ekspor laporan Excel multi-sheet asli menggunakan `rust_xlsxwriter`: `Ringkasan`, `Riwayat Transaksi`, `Anggaran & Target`, dan `Utang & Tagihan`.

## Struktur Proyek
- `src/models.rs` — Model data, enum, error domain, dan DTO serialisasi.
- `src/engine.rs` — Logika bisnis inti keuangan dan generator data contoh.
- `src/persistence.rs` — Sinkronisasi `localStorage`, JSON Backup/Restore, dan generator `.xlsx` (`rust_xlsxwriter`).
- `src/lib.rs` — Antarmuka `wasm-bindgen` (`FinanceApp`).
- `ui/` — Aplikasi web statis siap-deploy (`index.html`, `styles.css`, `format.js`, `charts.js`, `app.js`, serta `ui/pkg/` hasil kompilasi WASM).

## Cara Build & Menjalankan Lokal
```powershell
# 1. Jalankan unit test & clippy
cargo test
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings

# 2. Build paket WebAssembly ke folder ui/pkg
wasm-pack build --target web --release --out-dir ui/pkg

# 3. Sajikan folder ui secara statis
python -m http.server 8080 --directory ui
```

Untuk deployment produksi ke **GitHub Pages**, **Vercel**, atau **Netlify**, cukup publikasikan direktori `ui/` sebagai static site root.
