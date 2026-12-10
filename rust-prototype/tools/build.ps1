# -CI: GitHub runner mode. Runners have no GPU and no ROM, so the packaged-exe checks (they open a
# window and need ROM-only sprites/music) are skipped; core check, tests and the build still run.
# -TestsOnly: the core check and the tests, no game exe and no packaging (an everyday pull request's quick check).
# -ShaderCheck: the game's own tests also run the test that compiles every shader of the game (cargo feature shader-check; src/shader_compile.rs).
# -NoTests: run no test (D-868 and the line's own pushes: the game is built, or with -TestsOnly the tests are only compiled for the build cache).
param([switch]$Release, [switch]$CI, [switch]$TestsOnly, [switch]$NoTests, [switch]$ShaderCheck)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$env:RUSTUP_HOME = Join-Path $PSScriptRoot 'rustup'
$env:CARGO_HOME = Join-Path $PSScriptRoot 'cargo'
$env:PATH = "$env:CARGO_HOME\bin;C:\msys64\mingw64\bin;$env:PATH"
Push-Location $root
$feat = if ($ShaderCheck) { @('--features', 'shader-check') } else { @() }
try {
    if ($NoTests) {
        # No test runs. With -TestsOnly the test programs are compiled (the build cache the next pull request reads); without it the game is built below.
        if ($TestsOnly) {
            cargo build -p fr3d-core --bin firered-core-check --no-default-features --locked
            if ($LASTEXITCODE) { throw 'Core check build failed' }
            cargo test -p fr3d-core --lib --no-default-features --locked --no-run
            if ($LASTEXITCODE) { throw 'Gameplay checks did not compile' }
            if ($Release) { cargo test -p firered-native-prototype --release --bin firered-native-prototype @feat --locked --no-run }
            else { cargo test -p firered-native-prototype --bin firered-native-prototype @feat --locked --no-run }
            if ($LASTEXITCODE) { throw 'The game''s own tests did not compile' }
        }
    } else {
    cargo run -p fr3d-core --bin firered-core-check --no-default-features --locked
    if ($LASTEXITCODE) { throw 'Core startup/integration failed' }
    cargo test -p fr3d-core --lib --no-default-features --locked
    if ($LASTEXITCODE) { throw 'Gameplay checks failed' }
    # The game's own tests (binary crate): every one, none filtered out. Until 0.10.7 four modules of them ran here and the others nowhere.
    if ($Release) { cargo test -p firered-native-prototype --release --bin firered-native-prototype @feat --locked }
    else { cargo test -p firered-native-prototype --bin firered-native-prototype @feat --locked }
    if ($LASTEXITCODE) { throw 'The game''s own tests failed' }
    }
    if ($TestsOnly) { return }
    if ($Release) { cargo build -p fr3d-core -p firered-native-prototype --release --locked; $profile='release' }
    else { cargo build -p fr3d-core -p firered-native-prototype --locked; $profile='debug' }
    if ($LASTEXITCODE) { throw 'Build failed' }
    New-Item -ItemType Directory -Force output/data | Out-Null
    $packageExe = Join-Path $root 'output/FireRed Native 3D Prototype.exe'
    try { Copy-Item "target/$profile/firered-native-prototype.exe" $packageExe -ErrorAction Stop }
    catch [System.IO.IOException] {
        $packageExe = Join-Path $root 'output/FireRed Native 3D Prototype.pending.exe'
        Copy-Item "target/$profile/firered-native-prototype.exe" $packageExe
        Write-Host 'Rust game is open; update staged for the next run.bat launch.'
    }
    Copy-Item "target/$profile/firered-core-check.exe" 'output/FireRed Native Core Check.exe'
    Copy-Item 'data/*.json' 'output/data/'
    # Stand-in for the unpublished Let's Go field shader (assets/ is gitignored).
    New-Item -ItemType Directory -Force 'assets/shaders' | Out-Null
    Copy-Item -Force 'shaders/letsgo_field.wgsl' 'assets/shaders/'
    Copy-Item -Recurse -Force 'assets' 'output/'
    if (!(Test-Path 'output/config.ini')) {
        "[Prototype]`nbattle_slice=1`nsource_textures=1`nmusic=0`nfree_movement=1`nthird_person=1`ndiagonal_movement=1`ncamera_rotation=1`nsmooth_movement=1`n" | Set-Content 'output/config.ini'
    }
    if ((Get-Content 'output/config.ini' -Raw) -notmatch '(?m)^battle_slice=') {
        Add-Content 'output/config.ini' 'battle_slice=1'
    }
    foreach ($dll in @('libgcc_s_seh-1.dll','libstdc++-6.dll','libwinpthread-1.dll')) {
        Copy-Item "C:/msys64/mingw64/bin/$dll" output
    }
    if (-not $CI -and -not $NoTests) {
        # run-smoke.ps1 fails a smoke unless this run of this build wrote a passing result.
        $run = Join-Path $PSScriptRoot 'run-smoke.ps1'
        # A build with uncommitted changes counts only for the quick gate: its runs go to runs-quick.
        $q = @{}; if (git -C $root status --porcelain -- src shaders app build.rs Cargo.toml Cargo.lock) { $q.Quick = $true }
        & $run -Mode check -Exe $packageExe -NoResult @q | Out-Null
        & $run -Mode field-smoke -Exe $packageExe @q | Out-Null
        & $run -Mode scene-smoke -Exe $packageExe @q | Out-Null
        # Virtual-controller check of every gamepad mapping.
        & $run -Mode pad-smoke -Exe $packageExe @q | Out-Null
    }
} finally { Pop-Location }

