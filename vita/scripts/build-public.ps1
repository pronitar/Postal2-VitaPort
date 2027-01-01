param(
    [Parameter(Mandatory)][string]$VitaSdk,
    [Parameter(Mandatory)][string]$BuildDir,
    [string]$RustToolchain,
    [string]$MingwBin,
    [string]$LibVita2dSource,
    [ValidateRange(1,32)][int]$Jobs = 3,
    [switch]$Offline
)
$ErrorActionPreference = 'Stop'
$vita = Split-Path $PSScriptRoot
$VitaSdk = (Resolve-Path $VitaSdk).Path
$BuildDir = (New-Item -ItemType Directory -Force $BuildDir).FullName
$env:PATH = "$(Join-Path $VitaSdk 'bin');$env:PATH"
$cargo = 'cargo'
if ($RustToolchain) {
    $RustToolchain = (Resolve-Path $RustToolchain).Path
    $env:RUSTC = Join-Path $RustToolchain 'bin/rustc.exe'
    $cargo = Join-Path $RustToolchain 'bin/cargo.exe'
    $env:PATH = "$(Join-Path $RustToolchain 'lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained');$env:PATH"
}
if ($MingwBin) {
    $env:PATH = "$((Resolve-Path $MingwBin).Path);$env:PATH"
}

$env:CARGO_TARGET_DIR = $BuildDir
$env:RUSTC_BOOTSTRAP = '1'
$env:CARGO_TARGET_ARMV7_SONY_VITA_NEWLIBEABIHF_RUSTFLAGS = '-Ctarget-feature=-neon'
$nativeArgs = @{ VitaSdk = $VitaSdk; BuildDir = $BuildDir }
if ($LibVita2dSource) { $nativeArgs.LibVita2dSource = $LibVita2dSource }
& "$PSScriptRoot/build-native.ps1" @nativeArgs

$target = 'armv7-sony-vita-newlibeabihf'
$manifest = Join-Path $vita 'runtime/Cargo.toml'
$argsCargo = @('rustc','--bin','runtime-probe-4-16','--locked','--release','--jobs',"$Jobs",
    '-Zbuild-std=std,panic_abort','--target',$target,'--features','vita-console',
    '--manifest-path',$manifest)
if ($Offline) { $argsCargo += '--offline' }
$argsCargo += @('--','-Cdebuginfo=line-tables-only','-Cstrip=none',
    '-Clink-arg=-Wl,-u,sceUserMainThreadStackSize','-Clink-arg=-Wl,-z,nocopyreloc',
    '-Clink-arg=-Wl,--wrap=_init_vita_heap',
    '-Clink-arg=-Wl,--wrap=pte_osSemaphoreCancellablePend',
    '-Clink-arg=-Wl,--defsym=__sce_headroom=0x2000',
    '-Clink-arg=-T',('-Clink-arg=' + (Join-Path $PSScriptRoot 'armvita.x')))
$objects = 'scene-0.2.0','vita2d_texture-0.2.0','audio-0.2.0','utils-4.19-0.2.0','vita2d-2.5-0.2.0','native-threads',
    'directory-5.3b','debugScreen','vita2d_draw',
    'clear_f_gxp','clear_v_gxp','color_f_gxp','color_v_gxp','texture_f_gxp',
    'texture_tint_f_gxp','texture_v_gxp','console-0.2.0'
foreach ($name in $objects) {
    $object = Get-Item -LiteralPath (Join-Path $BuildDir "$name.o")
    $argsCargo += "-Clink-arg=$($object.FullName)"
}
foreach ($stub in 'SceAudio','ScePower','SceRtc','SceKernelThreadMgr','SceCtrl','SceTouch',
    'SceDisplay','SceSysmem','SceIofilemgr','SceGxm','SceSysmodule','SceAppMgr',
    'SceCommonDialog','SceLibKernel','SceProcessmgr') {
    $argsCargo += "-Clink-arg=-l${stub}_stub"
}
$argsCargo += '-Clink-arg=-lm'

# Cargo does not fingerprint C objects passed via linker arguments.
[IO.File]::SetLastWriteTimeUtc((Join-Path $vita 'runtime/map-loader-3.0/runtime-probe-4.16.rs'), [DateTime]::UtcNow)
& $cargo @argsCargo
if ($LASTEXITCODE -ne 0) { throw "Rust ARM link failed ($LASTEXITCODE)" }
$elf = Join-Path $BuildDir "$target/release/runtime-probe-4-16.elf"
& "$PSScriptRoot/pack-public.ps1" -VitaSdk $VitaSdk -Elf $elf -BuildDir $BuildDir
