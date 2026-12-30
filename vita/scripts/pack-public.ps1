param(
    [Parameter(Mandatory)][string]$VitaSdk,
    [Parameter(Mandatory)][string]$Elf,
    [Parameter(Mandatory)][string]$BuildDir
)
$ErrorActionPreference = 'Stop'
$vitaTools = Join-Path (Resolve-Path $VitaSdk).Path 'bin'
$elfPath = (Resolve-Path $Elf).Path
$buildDir = (Resolve-Path $BuildDir).Path
$assets = Join-Path (Split-Path $PSScriptRoot) 'assets'
$env:PATH = "$vitaTools;$env:PATH"

function Invoke-BuildTool([string] $Executable, [string[]] $ToolArgs) {
    & $Executable @ToolArgs
    if ($LASTEXITCODE -ne 0) { throw "$Executable failed ($LASTEXITCODE)" }
}

function Pack-PublicVpk {
    $entries = [ordered]@{
        'vita2d-LICENSE.txt' = 'licenses/vita2d.txt'
        'p2-LICENSE.txt' = 'licenses/p2.txt'
        'font21.bin' = 'font21.bin'
        'font-menu-4.18.bin' = 'font-menu-4.18.bin'
        'license-font-4.18.txt' = 'licenses/license-font-4.18.txt'
        'live417-icon0.png' = 'sce_sys/icon0.png'
        'live417-pic0.png' = 'sce_sys/pic0.png'
        'live417-bg0.png' = 'sce_sys/livearea/contents/bg0.png'
        'live417-startup.png' = 'sce_sys/livearea/contents/startup.png'
        'live417-template.xml' = 'sce_sys/livearea/contents/template.xml'
    }
    $archive = 'postal2-vita-0.1.3-public.vpk'
    $assetArgs = foreach ($name in $entries.Keys) {
        Copy-Item -LiteralPath (Join-Path $assets $name) -Destination $name -Force
        '-a'
        "$name=$($entries[$name])"
    }
    Invoke-BuildTool (Join-Path $vitaTools 'vita-pack-vpk.exe') (
        @('-s','param-runtime-0.1.3.sfo','-b','eboot-runtime-0.1.3.bin') + @($assetArgs) + @($archive)
    )
    Get-FileHash -LiteralPath $archive -Algorithm SHA256
}

# armvita.x leaves room for the metadata vita-elf-create appends to RX.
# Reject a missing reservation here instead of passing overlapping segments to the converter.
$armElf = [IO.File]::ReadAllBytes($elfPath)
$phoff = [BitConverter]::ToUInt32($armElf,28)
$phsize = [BitConverter]::ToUInt16($armElf,42)
$phcount = [BitConverter]::ToUInt16($armElf,44)
$loads = @(for($i=0; $i -lt $phcount; ++$i) {
    $ph = $phoff + $i*$phsize
    if ([BitConverter]::ToUInt32($armElf,$ph) -eq 1) {
        [pscustomobject]@{Address=[int64][BitConverter]::ToUInt32($armElf,$ph+8); Size=[BitConverter]::ToUInt32($armElf,$ph+20)}
    }
})
if ($loads.Count -ne 2) { throw 'Expected two ARM load segments' }
$headroom = $loads[1].Address - $loads[0].Address - $loads[0].Size
if ($headroom -lt 0x2000) { throw "Insufficient SCE metadata headroom ($headroom bytes)" }
Write-Output ("Verified SCE metadata headroom 0x{0:X} bytes" -f $headroom)
$armElf = $null
$symbols = & (Join-Path $vitaTools 'arm-vita-eabi-nm.exe') -C $elfPath
if ($LASTEXITCODE -ne 0) { throw 'ELF symbol inspection failed' }
if ($symbols -match 'rayon(_core)?::') { throw 'Unexpected Rayon symbols in ARM ELF' }
Write-Output 'Verified ARM ELF without Rayon symbols'
foreach ($required in 'scene_clock_exit37$', 'scene_clock_mhz37$',
    'scePowerGetArmClockFrequency$', 'scePowerSetArmClockFrequency$',
    'scePowerGetGpuClockFrequency$', 'scePowerSetGpuClockFrequency$',
    'scePowerGetGpuXbarClockFrequency$', 'scePowerSetGpuXbarClockFrequency$', 'scePowerGetBusClockFrequency$') {
    $match = $symbols | Select-String $required | Select-Object -First 1 -ExpandProperty Line
    if (!$match) { throw "Missing clock symbol ($required)" }
    Write-Output $match
}
if ($symbols -match 'scePowerSetBusClockFrequency$') { throw 'Unexpected system bus clock setter' }
foreach ($required in 'runtime_console_open$', 'scene_boot$', 'scene_init$', 'scene_input$', 'awards_count211$', 'awards_get211$', 'awards_pop211$', 'awards_slot211$', 'scene_draw$', '_newlib_heap_size_user$', '__wrap__init_vita_heap$', '^.* T _init_vita_heap$', 'preload_room49$', 'memory_log49$', 'sceKernelChangeThreadCpuAffinityMask$', 'sceKernelGetThreadCpuAffinityMask$', 'decode_models512$', 'scene_hint49$', 'p2_vm::.*>::begin_play$', 'p2_vm::.*>::tick_level$', 'rapier3d::pipeline::physics_pipeline::PhysicsPipeline>::step$') {
    $match = $symbols | Select-String $required | Select-Object -First 1 -ExpandProperty Line
    if (-not $match) { throw "Required ELF symbol not found ($required)" }
    Write-Output $match
}

foreach($want in '__wrap_sceCtrlPeekBufferPositive','__wrap_sceTouchPeek','pad82_frame','sceNetRecvfrom','scene_dev29','sceNetInit','sceNetSocket','sceNetBind','scene_cost74','details74','dev_ui29'){
    if($symbols -cmatch ("\s"+[regex]::Escape($want)+"$")){throw "DEV symbol in public: $want"}
}
Push-Location -LiteralPath $buildDir
try {
    Invoke-BuildTool (Join-Path $vitaTools 'vita-elf-create.exe') @('-s',$elfPath,'raw-runtime-0.1.3.velf')
    Invoke-BuildTool (Join-Path $vitaTools 'vita-make-fself.exe') @('-s','raw-runtime-0.1.3.velf','pad-0.1.3-test.bin')
    $rela = Join-Path $vitaTools 'psp2rela.exe'
    Invoke-BuildTool $rela @('-src=raw-runtime-0.1.3.velf','-dst=compact-0.1.3.velf')
    Invoke-BuildTool 'node.exe' @((Join-Path $PSScriptRoot 'expand-relocs-3.1b.cjs'),'compact-0.1.3.velf','runtime-0.1.3.velf')
    $optimizedPath = (Resolve-Path -LiteralPath 'runtime-0.1.3.velf').Path
    $optimized = [IO.File]::ReadAllBytes($optimizedPath)
    [Array]::Clear($optimized, 32, 4)
    [Array]::Clear($optimized, 46, 6)
    [IO.File]::WriteAllBytes($optimizedPath, $optimized)
    $original = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath 'raw-runtime-0.1.3.velf').Path)
    $textAddress = [BitConverter]::ToUInt32($original, 60).ToString('X8')
    $dataAddress = [BitConverter]::ToUInt32($original, 92).ToString('X8')
    Invoke-BuildTool $rela @('-src=runtime-0.1.3.velf','-dst=verify-runtime-0.1.3.elf','-static_mode',"-text_addr=$textAddress","-data_addr=$dataAddress")
    $replayed = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath 'verify-runtime-0.1.3.elf').Path)
    foreach ($segment in 0,1) {
        $header = 52 + 32 * $segment
        $start = [BitConverter]::ToInt32($original,$header + 4)
        $restored = [BitConverter]::ToInt32($replayed,$header + 4)
        $length = [BitConverter]::ToInt32($original,$header + 16)
        if ($length -ne [BitConverter]::ToInt32($replayed,$header + 16) -or
            [Convert]::ToBase64String($original,$start,$length) -cne [Convert]::ToBase64String($replayed,$restored,$length)) {
            throw "Replay mismatch in segment $segment"
        }
        Write-Output "Verified segment $segment ($length bytes)"
    }

    Invoke-BuildTool (Join-Path $vitaTools 'vita-make-fself.exe') @('-s','runtime-0.1.3.velf','eboot-runtime-0.1.3.bin')
    Invoke-BuildTool (Join-Path $vitaTools 'vita-mksfoex.exe') @('-s','APP_VER=00.13','-s','TITLE_ID=PVRT00020','Postal 2','param-runtime-0.1.3.sfo')
    Pack-PublicVpk
} finally {
    Pop-Location
}
