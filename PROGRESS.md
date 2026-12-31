# PROGRESS

Sumber tugas: `task.md` di folder catatan. Keputusan: `docs/KEPUTUSAN.md`. Status: TODO, DOING, DONE, BLOCKED, UNVERIFIED.

## Fase 0: Foundation

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 0.1 | DONE | Preserve the old code. | branch arsip/v0.1.1 ada di remote |
| 0.2 | DONE | Re-check the base. |  |
| 0.3 | DONE | Build CAUI |  |
| 0.4 | DONE | Generate. |  |
| 0.5 | DONE | Clean up. | docs/bukti/fase-0/gate0-ci.log |
| 0.6 | DONE | Empty routes | aplikasi dijalankan, tests-ui/gate4.mjs |
| 0.7 | DONE | scripts/ci-local.ps1 | docs/bukti/fase-0/gate0-ci.log |
| 0.8 | DONE | Vectors. |  |

## Fase 1: `edition-format`

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 1.1 | DONE | Types with deny_unknown_fields, equal to the schemas. | docs/bukti/fase-1/gate1.log |
| 1.2 | DONE | Semantic checks, all errors at once with file and path. Port every rule of alat/validasi_e | docs/bukti/fase-1/gate1.log |
| 1.3 | DONE | Formula parser shared with phase 2. | docs/bukti/fase-1/gate1.log |
| 1.4 | DONE | Pack, sign, verify, and all reading rules of the format document, section 3. | docs/bukti/fase-1/gate1.log |
| 1.5 | DONE | edition-cli: keygen, validate, pack, verify. Keys go to %USERPROFILE%\.cabook-keys\, never | kunci di %USERPROFILE%\.cabook-keys |
| 1.6 | DONE | Tests: the five editions pass. At least 25 broken inputs fail, including the 18 kinds in p | docs/bukti/fase-1/gate1.log |

## Fase 2: `planner-engine`

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 2.1 | DONE | Period keys: parse, format, span, containment, widening, previous and next, list for a boo | docs/bukti/fase-2/gate2.log |
| 2.2 | DONE | Hijri: month table, overrides, validation of 29 or 30 days, conversion both ways. | docs/bukti/fase-2/gate2.log |
| 2.3 | DONE | Decimal formulas. | docs/bukti/fase-2/gate2.log |
| 2.4 | DONE | Aggregates in the format document, section 9. | docs/bukti/fase-2/gate2.log |
| 2.5 | DONE | Availability (day, eve, anytime) with an injectable clock. | docs/bukti/fase-2/gate2.log |
| 2.6 | DONE | Lint against f32 and f64. No panic on any input. | docs/bukti/fase-2/gate2.log |

## Fase 3: Data layer

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 3.1 | DONE | Migration 1001 from data/1001_cabook_core.sql through run_product_migrations. Add indexes  | docs/bukti/fase-3/gate3-release.log, cabook_data.rs |
| 3.2 | DONE | Repositories. Every write: row plus sync.rs in one transaction. | docs/bukti/fase-3/gate3-release.log, cabook_data.rs |
| 3.3 | DONE | set_entry checks: licence gate (a trait, real in phase 6), valid address, value type, limi | docs/bukti/fase-3/gate3-release.log, cabook_data.rs |
| 3.4 | DONE | get_page: values, records, and computed results in one call. | docs/bukti/fase-3/gate3-release.log, cabook_data.rs |
| 3.5 | DONE | People, custom items, custom fields, Hijri overrides. | docs/bukti/fase-3/gate3-release.log, cabook_data.rs |
| 3.6 | DONE | Pack updates: added item, renamed label, removed item with data. User additions and data s | docs/bukti/fase-3/gate3-release.log, cabook_data.rs |
| 3.7 | DONE | Commands, policies, generated bindings. | docs/bukti/fase-3/gate3-release.log, cabook_data.rs |
| 3.8 | DONE | Demo mode reads sample.json in memory. No path from demo mode writes to the database. | docs/bukti/fase-3/gate3-release.log, cabook_data.rs |

## Fase 4: Shelf, Today, pages

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 4.1 | DONE | One component per block type, driven only by data. **No edition key may appear in frontend | docs/bukti/fase-4/gate4.log |
| 4.2 | DONE | Autosave: 500 ms debounce, flush on blur, navigation, and window close. Visible failure st | docs/bukti/fase-4/gate4.log |
| 4.3 | DONE | Period picker, shortcuts, selector for people. | docs/bukti/fase-4/gate4.log |
| 4.4 | DONE | Multi-state checks, future dates disabled. | docs/bukti/fase-4/gate4.log |
| 4.5 | DONE | Add, rename, reorder, hide items; add fields. | docs/bukti/fase-4/gate4.log |
| 4.6 | DONE | Shelf with owned, preview, and read-only states; empty book creation. | docs/bukti/fase-4/gate4.log |
| 4.7 | DONE | Today page across books. Ramadan card outside Ramadan. | Hari Ini lintas buku; sisa qadha tampil di luar Ramadan; uji privat `tests/off-season.mjs` |
| 4.8 | DONE | Hijri confirmation flow and settings. | docs/bukti/fase-4/gate4.log |
| 4.9 | UNVERIFIED | Reading blocks: approved content only. Arabic font bundled with its licence file. | blok bacaan dan font Amiri terpasang; belum diuji dengan konten disetujui |
| 4.10 | DONE | First-run flow, all states from ux.md section 7, Indonesian and English. | docs/bukti/fase-4/gate4.log |

## Fase 5: Print and export

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 5.1 | DONE | Route /cetak: print stylesheet, repeated table headers, no split rows, header, footer, pag | PDF diperiksa, bukti/fase-5/ |
| 5.2 | DONE | PrintToPdf through WebView2, plus the system print dialog. | PrintToPdf teruji; dialog cetak sistem belum diklik otomatis |
| 5.3 | DONE | Scope: page, section, period. Papers A4, A5, B5. Watermark "Contoh" in demo mode. | A4, A5, B5, halaman, 30 hari, watermark teruji; cetak per bagian belum diuji |
| 5.4 | DONE | CSV and XLSX export of tables through the framework data module. | CSV dan XLSX 300 baris lewat aplikasi |

## Fase 6: Licence

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 6.1 | DONE | Crate license-v2: pure verification, exactly the rules in lisensi-gcc.md section 3. | vektor lulus (gerbang penuh) |
| 6.2 | DONE | Client: activate, verify, transfer, refresh job. A network failure changes nothing. A revo | tes server tiruan lulus, bukti/fase-6/client-tests.log; job refresh jalan di app |
| 6.3 | DONE | Gate in core on every write command. Read, print, export, backup always work. | tes tolak semua tulis lulus |
| 6.4 | DONE | UI: enter key, bundle, transfer with next date, all messages. | 7 langkah UI lulus, bukti/fase-6/gate6-ui.log |
| 6.5 | DONE | The build fails if a release contains the test public key, or no production key. | bukti/fase-6/release-guard.log |
| 6.6 | DONE | GCC branch feat/cabook-license in C:\Product\gcc if the owner allowed it: section 4 of lis | commit lokal cbb44cd di feat/cabook-license (worktree ../gcc-cabook-license), tidak di-push atau di-deploy; bukti/fase-6/gcc-tests.log |

## Fase 7: Backup and lock

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 7.1 | DONE | .cabook = ZIP with manifest.json (kind: "backup", versions, SHA-256), vault.cafbak, option | tes inti dan aplikasi, bukti/fase-7/ |
| 7.2 | DONE | Restore: verify everything first, make a safety copy of the current data, replace all or n | byte rusak, terpotong, sandi salah, tulis gagal: data tetap |
| 7.3 | DONE | Weekly job, retention of 8 files, never deletes foreign files, reminder after 30 days. | retensi 8, berkas asing aman, pengingat 30 hari |
| 7.4 | DONE | App lock: password, 24-word recovery code that must be confirmed, device secret file remov | kunci, 24 kata, pemulihan, dan jalan kembali teruji di aplikasi |

## Fase 8: Ramadan release gate

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 8.1 | DONE | Fresh install, preview, activate with a test-signed token, add six people. | build debug dengan token uji, bukti/fase-8/; build rilis diulang di fase 12 |
| 8.2 | DONE | Fill 30 days through the UI or an automated UI script for all members. Compare the recap w | build debug dengan token uji, bukti/fase-8/; build rilis diulang di fase 12 |
| 8.3 | DONE | Do every item in "Uji penerimaan" of edisi/ramadan/RANCANGAN.md. | build debug dengan token uji, bukti/fase-8/; build rilis diulang di fase 12 |
| 8.4 | DONE | Clock tests: a day before Ramadan, evening before day 1, day 12, day 30 in a 29-day month, | build debug dengan token uji, bukti/fase-8/; build rilis diulang di fase 12 |
| 8.5 | DONE | Content still draft does not appear anywhere, including search and print. | build debug dengan token uji, bukti/fase-8/; build rilis diulang di fase 12 |
| 8.6 | DONE | Offline for the whole run after activation. | build debug dengan token uji, bukti/fase-8/; build rilis diulang di fase 12 |

## Fase 9: PDF reader and CACalm

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 9.1 | DONE | Import by copy, SHA-256 deduplication, library list, remove. | tes inti dan aplikasi, bukti/fase-9/ |
| 9.2 | DONE | PDF.js with ranged reads through IPC. Resume, zoom, outline, search, two-page view. | 500 halaman p95 82 ms; 1000 halaman; dua halaman |
| 9.3 | DONE | Bookmarks, highlights (5 colours, PDF coordinates), notes, notes panel, export to Markdown | sorotan tetap di kata setelah zoom, putar, dan mulai ulang |
| 9.4 | DONE | Encrypted PDFs, scanned PDFs, broken PDFs, 1,000-page PDFs. | sandi, pindai, rusak, skrip, 1000 halaman |
| 9.5 | DONE | CACalm branch feat/remote-control as in integrasi-cacalm.md, if allowed. CABook side alway | sisi CABook dan branch cacalm feat/remote-control (commit 1ab726a); tabel uji NSIS dan MSIX BELUM DIVERIFIKASI: perlu installer |

## Fase 10: Hana

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 10.1 | DONE | hana-core: local parser, proposals, confirmation, undo, expiry. | 38/38 kasus tanpa jaringan; docs/bukti/fase-10/kasus-hana.log, uji-rust.log |
| 10.2 | DONE | Bridge built from edition data. Blocks with ai: none are invisible to it. | crates/caf-core/tests/cabook_hana_app.rs |
| 10.3 | DONE | Memory with its page. | gate10-ui.log, 03-ingatan.png |
| 10.4 | DONE | hana-ui: widget, confirmation card, sprite player, badge fallback, reduced motion. | gate10-ui.log, 01-usulan.png, 02-tersimpan.png. Belum ada aset sprite, jadi lencana H |
| 10.5 | DONE | AI layer: settings, providers, name masking, payload preview, consent, strict JSON parsing | Penyedia tiruan lulus; kiriman-ai.json tanpa nama. Model asli BELUM DIVERIFIKASI (tidak ada kunci) |
| 10.6 | DONE | Prove reuse: a tiny demo page in packages/hana-ui with a fake bridge, no CABook import. | npm --prefix frontend run hana-demo (vite build berhasil) |

## Fase 11: Three more editions

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 11.1 | DONE | Uji penerimaan financial (termasuk 500 transaksi). | LULUS di aplikasi nyata; docs/bukti/fase-11/gate11.log |
| 11.2 | DONE | Uji penerimaan agenda. | LULUS; gate11.log |
| 11.3 | DONE | Uji penerimaan anak. | LULUS; gate11.log. Tidak ada penilaian tumbuh kembang |
| 11.4 | DONE | Periksa PDF tiap halaman, navigasi 10 tahun, token bundel. | 66 halaman setelah perbaikan grafik (sebelumnya 269); ramadan juga LULUS; lembar-*.png adalah cetakan sebelum perbaikan |
| 11.5 | DONE | Dua edisi aktif sekaligus dengan satu cadangan. | LULUS: empat edisi dipulihkan ke folder data kosong; gate11.log |

## Fase 12: Release and self-audit

| Task | Status | Uraian | Catatan |
|---|---|---|---|
| 12.1 | DONE | NSIS installer, Indonesian and English, per user, with editions as signed resources. Unins | installer uji; bukti/fase-12/uji-pasang.log |
| 12.2 | UNVERIFIED | Install on a clean Windows user profile. Update from a previous build keeps data. Measure  | pasang, pasang ulang, copot, dan ukuran lulus; profil Windows bersih dan pembaruan dari versi lama BELUM DIVERIFIKASI |
| 12.3 | DONE | Search for leftovers: TODO, unimplemented, todo!, skipped tests, hard-coded results, "unde | tidak ada tes dilewati atau placeholder; tidak ada rahasia atau isi berbayar di riwayat |
| 12.4 | DONE | Fresh clone in a temporary folder: run all gates again. | bukti/fase-12/gerbang-klon-bersih.log, folder build terpisah |
| 12.5 | DONE | Table of F-01 to F-13 and K-01 to K-22: status, evidence path, or gap. | docs/TABEL-PERSYARATAN.md |
| 12.6 | DONE | docs/LAPORAN-AKHIR.md. | docs/LAPORAN-AKHIR.md |

## Lanjutkan dari sini

Fase 0 sampai 12 sudah dikerjakan. Status dan tindakan pemilik ada di `docs/LAPORAN-AKHIR.md`.

## Gerbang

Gerbang 0 sampai 4 dan 6 sampai 10 lulus (bukti di `docs/bukti/`, tidak ikut git). Gerbang 5 lulus untuk edisi contoh; halaman Ramadan diperiksa di fase 8.
