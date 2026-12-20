param(
    [int]$Port = 8733,
    [int]$SinkPort = 8734,
    [string]$TargetDir = 'C:\t\muniment-opfs-probe',
    [string]$NeutralDir = 'C:\t',
    [string]$WasmBindgen = 'wasm-bindgen',
    [switch]$SkipFixture,
    [switch]$NoServe
)

$ErrorActionPreference = 'Stop'
$probeRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$repoRoot = (Resolve-Path (Join-Path $probeRoot '..\..')).Path
$toolchainFile = Join-Path $repoRoot 'rust-toolchain.toml'
$channelMatch = [regex]::Match((Get-Content -Raw -LiteralPath $toolchainFile), '(?m)^\s*channel\s*=\s*"([^"]+)"')
if (-not $channelMatch.Success) { throw "No toolchain channel in $toolchainFile." }
$channel = $channelMatch.Groups[1].Value
$env:RUSTUP_AUTO_INSTALL = '0'
$installed = @(rustup toolchain list | ForEach-Object { ($_ -split '\s+')[0] })
if (-not ($installed | Where-Object { $_ -eq $channel -or $_ -like "$channel-*" })) {
    throw "The repository pins Rust $channel ($toolchainFile), which is not installed. Install it with rustup; this runner does not fall back to another toolchain."
}
$env:RUSTUP_TOOLCHAIN = $channel
$rustcVersion = (rustc --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or -not $rustcVersion) { throw "rustc from toolchain $channel did not run." }
Write-Host "toolchain: $channel ($rustcVersion)"
$manifest = Join-Path $probeRoot 'Cargo.toml'
$env:CARGO_TARGET_DIR = $TargetDir
$env:MUNIMENT_OPFS_PROBE_COMMIT = (git -C $repoRoot rev-parse HEAD).Trim()
$ownedStatus = git -C $repoRoot status --porcelain -- crates/muniment-opfs-probe crates/muniment
$env:MUNIMENT_OPFS_PROBE_DIRTY = if ($ownedStatus) { 'true' } else { 'false' }

New-Item -ItemType Directory -Force -Path $TargetDir, $NeutralDir | Out-Null

function Get-TreeHash {
    param([string[]]$Files, [string]$Root)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $buffer = New-Object System.IO.MemoryStream
    foreach ($file in ($Files | Sort-Object)) {
        $relative = $file.Substring($Root.Length).TrimStart('\', '/').Replace('\', '/')
        $bytes = [System.IO.File]::ReadAllBytes($file)
        $text = [System.Text.Encoding]::UTF8.GetString($bytes).Replace("`r`n", "`n")
        $normalized = [System.Text.Encoding]::UTF8.GetBytes($text)
        $name = [System.Text.Encoding]::UTF8.GetBytes("$relative`n$($normalized.Length)`n")
        $buffer.Write($name, 0, $name.Length)
        $buffer.Write($normalized, 0, $normalized.Length)
    }
    $buffer.Position = 0
    ($sha.ComputeHash($buffer) | ForEach-Object { $_.ToString('x2') }) -join ''
}

Push-Location $NeutralDir
try {
    if (-not $SkipFixture) {
        cargo run --locked --manifest-path $manifest --release --bin fixture -- write (Join-Path $probeRoot 'fixtures')
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
} finally {
    Pop-Location
}

$excluded = '\\web\\pkg\\|\\receipts\\|\\target\\|\\node_modules\\'
$probeFiles = Get-ChildItem -Path $probeRoot -Recurse -File |
    Where-Object {
        $_.FullName -notmatch $excluded -and
        $_.Extension -notin @('.redb', '.md') -and
        $_.Name -ne '.gitignore'
    } | ForEach-Object { $_.FullName }
$env:MUNIMENT_OPFS_PROBE_SOURCE_SHA256 = Get-TreeHash -Files $probeFiles -Root $probeRoot

$lockPath = Join-Path $probeRoot 'Cargo.lock'
$env:MUNIMENT_OPFS_PROBE_MUNIMENT_SOURCE = "path crates/muniment @ $env:MUNIMENT_OPFS_PROBE_COMMIT"

$env:MUNIMENT_OPFS_PROBE_LOCK_SHA256 = if (Test-Path $lockPath) {
    Get-TreeHash -Files @($lockPath) -Root $probeRoot
} else { 'absent' }
$env:MUNIMENT_OPFS_PROBE_BUILT_AT = (Get-Date).ToUniversalTime().ToString('o')

Write-Host "probe source  sha256: $env:MUNIMENT_OPFS_PROBE_SOURCE_SHA256"
Write-Host "muniment source:      $env:MUNIMENT_OPFS_PROBE_MUNIMENT_SOURCE"
Write-Host "Cargo.lock    sha256: $env:MUNIMENT_OPFS_PROBE_LOCK_SHA256"

$bindgenVersion = (& $WasmBindgen --version).Trim()
if ($bindgenVersion -ne 'wasm-bindgen 0.2.129') {
    throw "The probe pins wasm-bindgen 0.2.129; got '$bindgenVersion'. Pass -WasmBindgen with the matching executable."
}

Push-Location $NeutralDir
try {
    cargo fmt --manifest-path $manifest --check
    if ($LASTEXITCODE -ne 0) { throw 'cargo fmt --check failed; run cargo fmt.' }
    cargo build --locked --manifest-path $manifest --config (Join-Path $probeRoot '.cargo\config.toml') --lib --release --target wasm32-unknown-unknown
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo test --locked --manifest-path $manifest --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

$wasm = Join-Path $TargetDir 'wasm32-unknown-unknown\release\muniment_opfs_probe.wasm'
& $WasmBindgen --target web --out-dir (Join-Path $probeRoot 'web\pkg') $wasm
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$url = "http://localhost:$Port/crates/muniment-opfs-probe/web/"
Write-Host "muniment OPFS probe: $url"
if ($NoServe) { exit 0 }

$sink = Start-Process -PassThru -FilePath 'python' `
    -ArgumentList @((Join-Path $probeRoot 'receipt-sink.py'), $SinkPort)
try {
    Write-Host "receipt sink on $SinkPort (pid $($sink.Id)). Press Ctrl+C to stop both."
    python -m http.server $Port --directory $repoRoot
} finally {
    if (-not $sink.HasExited) { Stop-Process -Id $sink.Id -Force }
}
