# Keputusan

## Rencana yang disetujui pemilik (2026-12-28)

Balasan pemilik, persis: "lanjutkan"

1. Repo `cabook`: kode lama disimpan di branch `arsip/v0.1.1`, isi `main` diganti, push ke `main` tiap gerbang lulus. Repo publik.
2. Edisi berbayar: `cabook-editions` belum ada, disimpan lokal di `C:\Product\cabook-editions`, tidak di-push.
3. CACalm: branch `feat/remote-control`, tanpa rilis.
4. GCC: branch `feat/cabook-license`, commit lokal, tanpa push dan deploy.
5. Kunci penandatangan di `%USERPROFILE%\.cabook-keys\`.
6. Pasang: `jsonschema`, dependensi proyek, dan bila belum ada `tauri-driver` serta `msedgedriver` (resmi Microsoft).
7. Kisah, kajian, dan doa disembunyikan sampai pemilik menandai disetujui.
8. Ramadan dulu, lalu tiga edisi lain.

Tidak dilakukan: deploy, rilis, tag, belanja, kirim pesan, ubah `caframework` dan `caui`.

## Pilihan tanpa bertanya
- Dokumen internal framework (`IDEA.md`, `PRD_AUDIT.md`, `STATUS.md`, `.cabook.yaml`) tidak disalin ke repo publik CABook.
- `app.toml` lolos `validate` tanpa perubahan.
