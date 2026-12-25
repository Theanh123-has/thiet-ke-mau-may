[CmdletBinding()]
param(
    [switch]$Setup,
    [switch]$DebugBuild,
    [switch]$Test,
    [switch]$Check,
    [switch]$Craft,
    [switch]$Run
)

$ErrorActionPreference = 'Stop'
$appDirectory = $PSScriptRoot
$toolsDirectory = Join-Path (Split-Path -Parent $appDirectory) '.studio-tools'
$localCargoHome = Join-Path $toolsDirectory 'cargo'
$localCargoExecutable = Join-Path $localCargoHome 'bin\cargo.exe'
$installedCargo = Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
$cargoCandidates = @(
    $localCargoExecutable
    if ($installedCargo) { $installedCargo.Source }
    if ($env:CARGO_HOME) { Join-Path $env:CARGO_HOME 'bin\cargo.exe' }
    if ($env:USERPROFILE) { Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
)
$cargoExecutable = $cargoCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
if ($Setup -or -not $cargoExecutable) { $cargoExecutable = $localCargoExecutable }
$useLocalToolchain = $cargoExecutable -eq $localCargoExecutable
$environmentNames = @('PATH', 'CARGO_HOME', 'RUSTUP_HOME', 'RUSTUP_TOOLCHAIN', 'CARGO_TARGET_DIR', 'CARGO_BUILD_JOBS')
$savedEnvironment = @{}
foreach ($name in $environmentNames) {
    $savedEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}

try {
    if ($useLocalToolchain) {
        $env:CARGO_HOME = $localCargoHome
        $env:RUSTUP_HOME = Join-Path $toolsDirectory 'rustup'
        $env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
    }
    $env:CARGO_TARGET_DIR = Join-Path $appDirectory 'target'
    if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '3' }
    $env:PATH = (Split-Path -Parent $cargoExecutable) + [IO.Path]::PathSeparator + $env:PATH

    if ($Setup -and $useLocalToolchain) {
        New-Item -ItemType Directory -Path $toolsDirectory -Force | Out-Null
        $installerPath = Join-Path $toolsDirectory 'rustup-init.exe'
        $installerDownloadPath = Join-Path $toolsDirectory 'rustup-init.download'
        try {
            $url = 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe'
            $checksum = (Invoke-RestMethod -Uri "$url.sha256" -UseBasicParsing).ToString().Trim().Split(' ')[0]
            Invoke-WebRequest -Uri $url -UseBasicParsing -OutFile $installerDownloadPath
            if ($checksum -notmatch '^[a-fA-F0-9]{64}$' -or (Get-FileHash -LiteralPath $installerDownloadPath -Algorithm SHA256).Hash -ne $checksum) {
                throw 'The Rust installer did not match the published checksum.'
            }
            Move-Item -LiteralPath $installerDownloadPath -Destination $installerPath -Force
        }
        finally {
            if (Test-Path -LiteralPath $installerDownloadPath -PathType Leaf) {
                Remove-Item -LiteralPath $installerDownloadPath -Force
            }
        }
        & $installerPath -y --no-modify-path --default-host x86_64-pc-windows-gnu --default-toolchain stable --profile minimal
        if ($LASTEXITCODE -ne 0) { throw 'The isolated Rust compiler setup failed.' }
        & (Join-Path $localCargoHome 'bin\rustup.exe') component add llvm-tools rustfmt clippy
        if ($LASTEXITCODE -ne 0) { throw 'Could not install the Rust build tools.' }
    }

    if (-not (Test-Path -LiteralPath $cargoExecutable -PathType Leaf)) {
        throw 'Cargo was not found on PATH, in CARGO_HOME, in your user profile, or in ../.studio-tools. Run build.cmd -Setup once with an approved compiler download, then run build.cmd.'
    }

    if ($useLocalToolchain) {
        $sysroot = & (Join-Path $localCargoHome 'bin\rustc.exe') --print sysroot
        if ($LASTEXITCODE -ne 0) { throw 'The local compiler is incomplete. Run build.cmd -Setup.' }
        $gnuBin = Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-gnu\bin'
        # LLVM's multi-call driver selects its dlltool mode from argv[0].
        # GNU dlltool also needs an assembler absent from the minimal bundle.
        $driver = Join-Path $gnuBin 'llvm-ar.exe'
        $shimDir = Join-Path $toolsDirectory 'bin'
        $dllTool = Join-Path $shimDir 'dlltool.exe'
        if (!(Test-Path -LiteralPath $driver)) { throw 'Missing llvm-tools. Run build.cmd -Setup.' }
        if ($Setup -or !(Test-Path -LiteralPath $dllTool) -or (Get-Item -LiteralPath $driver).LastWriteTimeUtc -ne (Get-Item -LiteralPath $dllTool).LastWriteTimeUtc) {
            New-Item -ItemType Directory -Path $shimDir -Force | Out-Null
            Copy-Item -LiteralPath $driver -Destination $dllTool -Force
        }
        $env:PATH = "$shimDir;$sysroot\bin;$gnuBin\self-contained;$env:PATH"
    }
    if ($Craft) {
        $craftExe = 'D:\Projects\CraftAnything\craft-anything.exe'
        if (!(Test-Path -LiteralPath $craftExe)) { throw 'Set the Craft Anything path in build.ps1.' }
        Start-Process -FilePath $craftExe -WorkingDirectory (Split-Path -Parent $craftExe) -WindowStyle Normal
        return
    }
    Push-Location $appDirectory
    try {
        if ($Test) {
            & $cargoExecutable test --locked
            if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
            return
        }
        if ($Check) {
            & $cargoExecutable build --quiet --locked
            if ($LASTEXITCODE -ne 0) { throw 'Development build failed.' }
            return
        }
        $buildArguments = @('build', '--locked')
        if (-not $DebugBuild) { $buildArguments += '--release' }
        & $cargoExecutable @buildArguments
        if ($LASTEXITCODE -ne 0) { throw 'The application build failed. See the compiler output above.' }
        $profileDirectory = if ($DebugBuild) { 'debug' } else { 'release' }
        $executablePath = Join-Path $env:CARGO_TARGET_DIR "$profileDirectory\ps300b-rebuilt.exe"
        if (-not (Test-Path -LiteralPath $executablePath -PathType Leaf)) {
            throw "Cargo finished without producing the expected application: $executablePath"
        }
        $rcedit = Join-Path $toolsDirectory 'bin\rcedit-x64.exe'
        $iconPath = Join-Path $appDirectory 'assets\app.ico'
        if ((Test-Path -LiteralPath $rcedit -PathType Leaf) -and (Test-Path -LiteralPath $iconPath -PathType Leaf)) {
            & $rcedit $executablePath --set-icon $iconPath
            if ($LASTEXITCODE -ne 0) { throw 'Could not embed the application icon.' }
        }
        Write-Host ('Built: ' + $executablePath)
        if ($Run) {
            Start-Process -FilePath $executablePath -WorkingDirectory $appDirectory -WindowStyle Normal
        }
    }
    finally {
        Pop-Location
    }
}
finally {
    foreach ($name in $environmentNames) {
        [Environment]::SetEnvironmentVariable($name, $savedEnvironment[$name], 'Process')
    }
}
