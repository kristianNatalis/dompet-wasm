$ErrorActionPreference = 'Stop'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

Write-Host "Menjalankan unit test Rust..."
cargo test

Write-Host "Memeriksa clippy (native & wasm32)..."
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings

Write-Host "Membangun WebAssembly (release) ke ui/pkg..."
wasm-pack build --target web --release --out-dir ui/pkg
if (Test-Path "ui/pkg/.gitignore") {
    Remove-Item "ui/pkg/.gitignore" -Force
}

Write-Host "Build selesai! Jalankan server statis pada folder 'ui' (misal: python -m http.server 8080 --directory ui)."
