# PROGRESS

Sumber tugas: `C:\Notes\notes\4 - Product\9 CABook\task.md`. Keputusan: `docs/KEPUTUSAN.md`.

| Task | Status | Bukti / catatan |
|---|---|---|
| 0.1 Arsip kode lama | DONE | branch `arsip/v0.1.1` ada di remote, SHA 2dfd291 |
| 0.2 Cek basis framework | DONE | `docs/bukti/fase-0/0.2-rust.log`, `0.2-frontend.log` (231 tes Rust, 51 tes frontend) |
| 0.3 Build CAUI | DONE | `0.3-caui.log`; lihat `docs/HAMBATAN.md` |
| 0.4 Generate | DONE | `0.4-generate.log` |
| 0.5 Bersihkan | DOING | template dibuang, tema, ikon, fitur default, guard, tes menu. Frontend: check 0 error, 44 tes lulus (belum disimpan ke log). Sisi Rust BELUM DIVERIFIKASI |
| 0.6 Empat rute kosong | DOING | rute ada; aplikasi belum pernah dijalankan |
| 0.7 ci-local.ps1 | DOING | skrip ditulis, BELUM DIVERIFIKASI; workflow GitHub belum disesuaikan |
| 0.8 Vektor dan edisi contoh | DONE | `tests/vectors`, `skema`, `data`, `editions/contoh` (lulus validator Python) |
| Gerbang 0 | TODO | belum boleh push ke `main` |
| Fase 1 sampai 12 | TODO | |

## Lanjutkan dari sini
1. Jalankan `scripts/ci-local.ps1`, perbaiki sampai keluar 0.
2. Sesuaikan `.github/workflows`, jalankan aplikasi di Windows, cek database terenkripsi (gerbang 0), lalu push `main`.
3. Hapus folder sementara `C:\Product\_cabtmp-caframework` dan `C:\Product\_cabtmp-gen`.
