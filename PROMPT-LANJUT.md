# Prompt untuk sesi baru

Tempel seluruh isi blok di bawah ke sesi baru (folder `C:\Product\cabook`, mode izin Auto).
Bila sesi berhenti, tempel blok yang sama lagi di sesi baru.

```text
Continue building CABook 1.0 to the end, on your own. Reply to me in Bahasa Indonesia.

Repo: C:\Product\cabook
Docs folder: C:\Notes\notes\4 - Product\9 CABook
Private editions (local git repo, never push, never copy into the public repo): C:\Product\cabook-editions

First read, in this order: PROGRESS.md, docs/KEPUTUSAN.md, docs/HAMBATAN.md, then prompt-ultra.md, task.md and context.md in the docs folder. Follow prompt-ultra.md. I already confirmed the plan (see docs/KEPUTUSAN.md), so skip section 1 and do not ask me anything. Where in doubt, take the safest reversible choice and log it. I approve: commits; pushing main (after a green gate) and arsip/v0.1.1 of cabook; installing project dependencies, tauri-driver from crates.io and msedgedriver from Microsoft; branch feat/remote-control in cacalm and feat/cabook-license in gcc, local commits only. No deploy, release, tag, force-push, purchases, or messages to anyone. Do not change caframework or caui sources.

Work until phase 12 is finished. Do not stop after a phase, and do not end your turn to report progress. A blocker goes to docs/HAMBATAN.md (at most three attempts), then continue with other work. Stop only for the reasons in prompt-ultra.md section 4. Never claim something works without real command output saved under docs/bukti/.

Known facts about this machine and repo:
- Last gate run: clippy passed; cargo test failed only in caf-core test `arch` (tauri_command_registry_build_script_and_acl_agree): the ai_* commands of mod-ai-advanced are still registered or listed in the build script/ACL but have no policy entry now that the feature is off. 92 Rust tests had passed before it stopped; later tests have not run.
- State at hand-over: phase 0 gate not yet green. Run scripts/ci-local.ps1 first. crates/edition-format and crates/planner-engine are written and their tests passed; phase 1.5 (keygen) and the gate evidence for phases 1 and 2 are still missing.
- crates/caf-core/src/cabook/ (mod.rs, store.rs) is written but NOT registered in lib.rs, never compiled, and mod.rs declares a `page` module that does not exist yet. caf-core will need edition-format and planner-engine as dependencies.
- The data folder variable is CABOOK_DATA_DIR (not CAF_DATA_DIR). Every test must set it to a temporary folder. Never touch %APPDATA%\com.fathforce.cabook.
- Strawberry Perl must be first on PATH for the SQLCipher build: C:\Strawberry\perl\bin.
- Cargo's target folder is C:\cargo-shared\target. Disk is tight (about 20 GB free). Set CARGO_INCREMENTAL=0. Delete only build output you created.
- CAUI: `pnpm run package` fails on CRLF; use `pnpm exec svelte-kit sync; pnpm exec svelte-package`.
- The frontend must be built before any cargo build of caf-app.
- Run long commands in the background, one cargo command at a time, and do not edit Rust sources while the gate runs.
- tools/dashboard.py writes docs/dashboard.html every 10 seconds. Start it in the background, and keep PROGRESS.md current after every task (same table format).

Finish with docs/LAPORAN-AKHIR.md and the same content as your last message.
```
