# CABook local gate (infra.md section 5). Exits non-zero on the first failure.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$env:PATH = "C:\Strawberry\perl\bin;$env:PATH"
$env:CI = 'true'
$env:CABOOK_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) ("cabook-ci-" + [guid]::NewGuid())
function Invoke-Step([string]$Name, [scriptblock]$Block) {
  Write-Host ">>> $Name"
  & $Block
  if ($LASTEXITCODE -ne 0) { Write-Host "FAILED: $Name"; exit 1 }
}
# The frontend is built first: tauri::generate_context! needs frontend/build.
Invoke-Step 'npm ci' { npm --prefix frontend ci }
Invoke-Step 'npm run check' { npm --prefix frontend run check }
Invoke-Step 'npm run build' { npm --prefix frontend run build }
Invoke-Step 'npm test' { npm --prefix frontend test }
Invoke-Step 'cargo fmt' { cargo fmt --all -- --check }
Invoke-Step 'cargo clippy' { cargo clippy --workspace --all-targets -- -D warnings }
Invoke-Step 'cargo test' { cargo test --workspace }
Invoke-Step 'codegen check' { cargo run -p caf-xtask -- codegen --check }
Invoke-Step 'guard' { cargo run -p caf-xtask -- guard }
Invoke-Step 'edition validator (Python)' { python alat/validasi_edisi.py editions/contoh }
Invoke-Step 'edition validator (Rust)' { cargo run -q -p edition-cli -- validate editions/contoh }
Invoke-Step 'secrets and paid content' { python scripts/cek-repo.py }
Write-Host 'ALL STEPS PASSED'
