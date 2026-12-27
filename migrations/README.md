# Migrasi

Migrasi SQLx untuk PostgreSQL dan PostGIS. Setiap modul memakai skema basis data sendiri. `agora-api` menjalankan migrasi yang belum diterapkan saat mulai. Migrasi yang sudah dipakai tidak boleh diubah; buat berkas baru.

Tabel baru harus diberi hak dan kebijakan Row-Level Security untuk peran `agora_app`, seperti di migrasi 0010. Uji `semua_tabel_punya_kebijakan` gagal bila terlewat.
