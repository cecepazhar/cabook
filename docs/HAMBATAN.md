# Hambatan dan catatan port

## CAUI: `pnpm run package` gagal di Windows (Fase 0.3)
- Perintah: `pnpm run package` di `C:\Product\caui`
- Output: `stale: src/lib/tokens/tokens.css (run pnpm tokens)`
- Sebab (dugaan): `core.autocrlf=true` membuat file berakhiran CRLF, pembanding token menganggapnya berbeda.
- Cara yang dipakai: `pnpm exec svelte-kit sync && pnpm exec svelte-package`. Sumber CAUI tidak diubah.
- Catatan untuk CAUI: tambahkan `.gitattributes` `eol=lf` atau normalisasi di `build-tokens.mjs`.

## Tes arsitektur ACL tidak mengenal modul `ai_advanced` yang mati (Fase 0)
- Gejala: `tauri_command_registry_build_script_and_acl_agree` gagal dengan 17 perintah `ai_*` "tanpa policy entry".
- Sebab: tes hanya membaca `[modules]` di `app.toml`, sedangkan `ModulesSection` tidak punya kunci `ai_advanced`. Modul itu mati lewat fitur default Cargo.
- Perbaikan di salinan produk: tes juga membaca fitur default `caf-app`. Aturan yang diperiksa tidak berubah.
- Catatan untuk CAFramework: berlaku sama untuk produk mana pun yang mematikan `mod-ai-advanced`.

## 2026-12-28: job bawaan framework hanya melapor sukses

`backup.scheduled`, `backup.overdue_reminder`, dan `audit.prune` di `crates/caf-core/src/scheduler/builtin.rs` mengembalikan pesan berhasil tanpa mengerjakan apa pun. Ini berasal dari framework. Fase 7.3 mengganti job backup dengan yang nyata; perbaikan untuk CAFramework perlu dibawa terpisah.

