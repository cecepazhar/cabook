# Tabel persyaratan PRD (tugas 12.5)

Status per 29-12-2026. "Lulus" berarti ada uji yang benar-benar dijalankan; log ada di `docs/bukti/`.
Uji edisi berbayar dan jam tiruan hanya berjalan di build debug dengan kunci lisensi uji.

## Fitur

| ID | Fitur | Status | Bukti | Celah |
|---|---|---|---|---|
| F-01 | Rak buku | Lulus | fase-4, fase-12/uji-pasang.log | |
| F-02 | Mesin halaman | Lulus | fase-3, fase-4, fase-12/gate4-ulang.log | Kolom bersyarat `show_if` masih ditampilkan keduanya |
| F-03 | Kalender | Lulus | fase-8/gate8.log, uji privat `tests/ask-start.mjs` | Menjelang Ramadan, Hari Ini menautkan ke Pengaturan; belum ada tiga tombol maju/sesuai/mundur |
| F-04 | Tambah sendiri | Lulus | fase-4, fase-8 | |
| F-05 | Hari Ini | **Sebagian** | fase-4, fase-8 | Di luar Ramadan hanya hitungan hari; **sisa qadha belum tampil di Hari Ini** |
| F-06 | Cetak dan PDF | Lulus | fase-5, fase-11 | |
| F-07 | Lisensi | Lulus terhadap server tiruan | fase-6 | Belum pernah diuji terhadap GCC produksi |
| F-08 | Backup | Lulus | fase-7, fase-11 | Dialog pilih berkas tidak diklik otomatis |
| F-09 | Pembaca PDF | Lulus | fase-9, fase-12/gate9-ulang.log | |
| F-10 | CACalm | Sebagian terverifikasi | fase-9 | CACalm tidak terpasang di mesin uji; tabel uji NSIS dan MSIX BELUM DIVERIFIKASI |
| F-11 | Hana dasar | Lulus | fase-10, fase-12/gate10-ulang.log | Hanya Bahasa Indonesia |
| F-12 | Hana AI | Lulus terhadap penyedia tiruan | fase-10 | Model asli BELUM DIVERIFIKASI (tidak ada kunci) |
| F-13 | Animasi Hana | **Belum ada** | | Menunggu aset (OA-3); sekarang lencana huruf "H" |

## Keputusan

| ID | Status | Catatan |
|---|---|---|
| K-01, K-02, K-03 | Terpenuhi | Windows saja; isi di aplikasi, cetak dan PDF |
| K-04, K-05 | Terpenuhi | Halaman dibuka di kedua ujung sepuluh tahun (fase-11) |
| K-06 | Core dan 4 edisi terbangun | "Siap jual" masih menunggu OA-2, OA-4, OA-5 |
| K-07, K-08 | Lulus terhadap server tiruan | fase-6 |
| K-09 | Terpenuhi | |
| K-10 | Di luar aplikasi | Harga diatur di toko (OA-5) |
| K-11 | Terpenuhi | Branch `arsip/v0.1.1` ada di remote |
| K-12 | Terpenuhi | Repo privat masih lokal saja (OA-1); tidak ada isi berbayar di riwayat publik |
| K-13 | Terpenuhi | fase-9 |
| K-14 | Sebagian | Lihat F-10 |
| K-15 | Terpenuhi | |
| K-16 | Gerbangnya berjalan | 34 isi agama masih draf dan tersembunyi (OA-2) |
| K-17 | Sebagian | Lihat F-12 |
| K-18 | Terpenuhi | fase-10; besok tidak bisa dicentang |
| K-19 | Terpenuhi | `crates/hana-core`, `packages/hana-ui` |
| K-20 | Terpenuhi | `crates/license-v2` |
| K-21 | Terpenuhi | Aksen teal |
| K-22 | Terpenuhi | Vektor "ALL_ACCESS tanpa CABook" |

## Ukuran mutu (PRD bagian 9)

| Hal | Target | Hasil | Catatan |
|---|---|---|---|
| Buka sampai siap diisi | ≤ 3 s, median 10 kali | 1,4 s (terburuk 2,0 s) | Build rilis terpasang, mesin pengembang |
| Halaman dengan 100.000 isian | ≤ 200 ms | median 4 ms (hari), 9 ms (bulan) | Uji inti, build rilis |
| Rekap Ramadan 8 orang | ≤ 300 ms | median 115 ms | 240 centang, build debug |
| Pindah halaman PDF 500 halaman | ≤ 300 ms p95 | 53 ms | build debug |
| Memori diam, semua proses | ≤ 300 MB | 90 MB private working set | Jumlah working set termasuk halaman bersama 365 MB, di atas angka target |
| Installer | ≤ 40 MB | 7,3 MB | |
| Aplikasi dimatikan paksa | maks. 1 s ketikan hilang | Lulus | Penulis basis data dan kolom nama |
| Kontras dan keyboard | WCAG AA, semua alur | axe lulus terang dan gelap; isi sel harian lulus dengan keyboard | "Semua alur tanpa mouse" BELUM DIVERIFIKASI |
