# AGORA

Platform data survei dan sensus: backend Rust (Axum), web Svelte dengan Tailwind CSS, dan PostgreSQL dengan PostGIS. Semua modul sudah ada kecuali aplikasi Android (`apps/capi`, `crates/agora-device`).

## Susunan

| Folder | Isi |
|---|---|
| `crates/agora-form` | Mesin kuesioner tanpa I/O (native dan WASM) |
| `crates/agora-sampling` | Algoritma penarikan sampel tanpa I/O |
| `crates/agora-sync-proto` | Tipe pesan bersama server dan perangkat |
| `crates/modules/*` | Modul backend, satu crate per modul |
| `crates/agora-api` | Rute Axum dan perakitan modul |
| `crates/agora-worker` | Pekerjaan latar |
| `crates/agora-device` | Penyimpanan dan sinkronisasi di Android (fase 3) |
| `apps/web` | Manajemen, perancang, wawancara |
| `apps/cawi` | Pengisian oleh responden |
| `apps/capi` | Tauri 2 Android (fase 3) |
| `packages/form-ui` | Komponen kuesioner Svelte |
| `packages/ui` | Sistem desain |
| `packages/api-client` | Klien TypeScript dari OpenAPI |
| `migrations` | Migrasi basis data |
| `deploy` | Berkas pemasangan |

## Aturan modul

Modul hanya memanggil antarmuka publik modul lain, bukan tabelnya. Ketergantungan antarmodul tertulis di `Cargo.toml` masing-masing; Cargo menolak ketergantungan melingkar.

## Menjalankan

Perlu Rust 1.101 atau lebih baru dengan target `wasm32-unknown-unknown`, `wasm-bindgen-cli`, npm, dan Docker. Node yang sesuai dipasang lokal lewat paket npm `node`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked   # versinya harus sama dengan wasm-bindgen di Cargo.lock
npm install
cp .env.example .env                      # lalu isi AGORA_KEY
docker compose -f deploy/compose.yaml up -d
```

Lalu jalankan di tiga terminal:

```sh
cargo run -p agora-api      # http://127.0.0.1:8080
npm run dev:web             # http://localhost:5190, untuk petugas dan pengelola
npm run dev:cawi            # http://localhost:5191, untuk responden
```

### Akun bawaan

Saat basis data masih kosong, `agora-api` membuat satu akun untuk setiap peran:

| Email | Peran |
|---|---|
| `superadmin@agora.local` | Semua peran, di semua kegiatan dan wilayah |
| `admin@agora.local` | Admin sistem |
| `manajer@agora.local` | Manajer kegiatan |
| `perancang@agora.local` | Perancang kuesioner |
| `metodolog@agora.local` | Metodolog |
| `pengawas@agora.local` | Pengawas |
| `petugas@agora.local` | Petugas |
| `analis@agora.local` | Analis |

Semuanya memakai kata sandi dari `AGORA_SANDI_AWAL`, minimal 10 karakter. Bila variabel itu kosong, kata sandinya acak, tercetak sekali di terminal, dan wajib diganti saat pertama masuk. Untuk pemakaian sungguhan, biarkan kosong, lalu ganti emailnya atau nonaktifkan akun yang tidak dipakai.

Superadmin tetap tunduk pada pemisahan tugas: ia tidak bisa memeriksa dokumen yang diisinya sendiri atau memutuskan permintaannya sendiri. Bila tidak ada pengelola yang bisa masuk, buat superadmin baru:

```sh
cargo run -p agora-api -- buat-admin nama@instansi.go.id "Nama Lengkap"
```

`agora-api` membaca `.env`, menjalankan migrasi, dan menjalankan pekerja latar (email, ekspor, pola isian) saat mulai.

## Urutan kerja satu survei

1. Admin membuat akun, mengunggah wilayah, dan bila perlu mewajibkan autentikasi dua faktor.
2. Perancang menyusun kuesioner secara visual atau lewat teks, mengujinya, lalu menerbitkannya.
3. Manajer membuat kegiatan dan tahapnya, mengunggah daftar unit atau membagikan blok untuk listing, lalu memulai kegiatan.
4. Metodolog membekukan kerangka dan menarik sampel, bila surveinya memakai sampel.
5. Manajer membagikan tugas ke petugas, atau mengirim undangan pengisian mandiri.
6. Pengawas memeriksa kiriman; kemajuan dan mutunya terlihat di dasbor.
7. Dokumen dijadikan final, lalu analis mengekspor data.

## Pemasangan

| Variabel | Dipakai | Guna |
|---|---|---|
| `AGORA_KEY` | API, pekerja | Kunci enkripsi identitas, 64 digit heksadesimal |
| `AGORA_SANDI_AWAL` | API | Kata sandi akun bawaan, khusus percobaan |
| `AGORA_SMTP_URL`, `AGORA_EMAIL_FROM` | API, pekerja | Pengiriman email |
| `DATABASE_URL` | API, pekerja | Pemilik basis data. Dipakai untuk migrasi, lalu setiap koneksi berpindah ke peran `agora_app` yang dibatasi per organisasi |
| `AGORA_WORKER=off` | API | Bila `agora-worker` dijalankan sebagai proses sendiri |
| `AGORA_API_URL` | web, cawi | Alamat API dari server SvelteKit |
| `AGORA_CAWI_URL` | web | Alamat publik aplikasi responden, ditulis di undangan dan surat tugas |
| `ORIGIN` | web, cawi | Alamat publik aplikasi itu sendiri, dengan HTTPS |
| `BODY_SIZE_LIMIT` | web, cawi | Isi `40M`, supaya unggahan foto dan CSV besar tidak ditolak |
| `ADDRESS_HEADER` | cawi | Kepala berisi alamat pengunjung bila di belakang proksi, misalnya `X-Forwarded-For` |

API tidak boleh dibuka ke internet; hanya web dan cawi yang memanggilnya. Simpan `AGORA_KEY` terpisah dari cadangan basis data.

## Memeriksa

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace      # perlu basis data menyala
npm run check
npm run build
```

Uji beban memakai basis data kosong tersendiri, jangan basis data yang dipakai. Petunjuknya ada di awal `scripts/beban.mjs`.

Setelah rute API berubah, jalankan `npm run gen:api`. Kueri SQL diperiksa saat kompilasi terhadap `DATABASE_URL`, atau terhadap folder `.sqlx` bila variabel itu tidak ada. Setelah kueri berubah, jalankan `cargo sqlx prepare --workspace` (pasang dengan `cargo install sqlx-cli --no-default-features --features postgres`) dan ikutkan `.sqlx` ke Git.
