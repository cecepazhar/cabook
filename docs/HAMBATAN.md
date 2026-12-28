# Hambatan dan catatan port

## CAUI: `pnpm run package` gagal di Windows (Fase 0.3)
- Perintah: `pnpm run package` di `C:\Product\caui`
- Output: `stale: src/lib/tokens/tokens.css (run pnpm tokens)`
- Sebab (dugaan): `core.autocrlf=true` membuat file berakhiran CRLF, pembanding token menganggapnya berbeda.
- Cara yang dipakai: `pnpm exec svelte-kit sync && pnpm exec svelte-package`. Sumber CAUI tidak diubah.
- Catatan untuk CAUI: tambahkan `.gitattributes` `eol=lf` atau normalisasi di `build-tokens.mjs`.
